use clap::Parser;
use std::process;
use tokio::signal;
use log::{info, warn};
use shared::{init_logging, error::ReverseProxyResult, logging::*, log_error};

mod cli;
mod config;
mod connection;
mod tcp_proxy;

#[cfg(test)]
mod reconnection_tests;

use cli::Cli;
use config::ClientConfig;
use connection::ConnectionManager;

/// Set up signal handlers for graceful shutdown
async fn setup_signal_handlers() -> ReverseProxyResult<()> {
    #[cfg(unix)]
    {
        let mut sigint = signal::unix::signal(signal::unix::SignalKind::interrupt())?;
        let mut sigterm = signal::unix::signal(signal::unix::SignalKind::terminate())?;
        
        tokio::select! {
            _ = sigint.recv() => {
                println!("Received SIGINT (Ctrl+C)");
            }
            _ = sigterm.recv() => {
                println!("Received SIGTERM");
            }
        }
    }
    
    #[cfg(windows)]
    {
        let mut ctrl_c = signal::windows::ctrl_c()?;
        let mut ctrl_break = signal::windows::ctrl_break()?;
        let mut ctrl_close = signal::windows::ctrl_close()?;
        let mut ctrl_shutdown = signal::windows::ctrl_shutdown()?;
        
        tokio::select! {
            _ = ctrl_c.recv() => {
                println!("Received Ctrl+C");
            }
            _ = ctrl_break.recv() => {
                println!("Received Ctrl+Break");
            }
            _ = ctrl_close.recv() => {
                println!("Received Ctrl+Close");
            }
            _ = ctrl_shutdown.recv() => {
                println!("Received shutdown signal");
            }
        }
    }
    
    Ok(())
}

#[tokio::main]
async fn main() -> ReverseProxyResult<()> {
    // Initialize crypto provider for rustls
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Failed to install crypto provider");
    
    // Initialize logging system
    env_logger::init();
    init_logging("CLIENT");
    
    let cli = Cli::parse();

    match ClientConfig::from_cli_and_env(&cli) {
        Ok(config) => {
            // Log configuration details
            log_connection_event("Configuration loaded", &ConnectionEventDetails {
                endpoint: Some(config.server_endpoint.to_string()),
                subdomain: Some(config.subdomain.clone()),
                local_port: Some(config.local_port),
                ..Default::default()
            });

            // Create and initialize connection manager
            let mut connection_manager = ConnectionManager::new(config);
            
            if let Err(e) = connection_manager.initialize().await {
                log_error!(e, "CLIENT", "Failed to initialize connection manager");
                process::exit(1);
            }

            // Connect to server
            match connection_manager.connect().await {
                Ok(public_url) => {
                    info!("✓ Connected successfully!");
                    info!("✓ Public URL: {}", public_url);
                    info!("✓ Press Ctrl+C to stop");

                    // Log successful connection
                    log_connection_event("Connection established", &ConnectionEventDetails {
                        endpoint: Some(public_url.clone()),
                        ..Default::default()
                    });

                    // Set up signal handling for graceful shutdown
                    let shutdown_signal = setup_signal_handlers();
                    let monitoring = connection_manager.start_monitoring();

                    // Wait for either shutdown signal or monitoring to complete
                    tokio::select! {
                        shutdown_result = shutdown_signal => {
                            match shutdown_result {
                                Ok(_) => {
                                    info!("Shutdown signal received, cleaning up...");
                                    log_shutdown_event("Graceful shutdown initiated", &ShutdownDetails {
                                        graceful: true,
                                        ..Default::default()
                                    });
                                    
                                    if let Err(e) = connection_manager.graceful_shutdown().await {
                                        log_error!(e, "CLIENT", "Error during graceful shutdown");
                                        process::exit(1);
                                    }
                                    
                                    log_shutdown_event("Shutdown completed", &ShutdownDetails {
                                        graceful: true,
                                        ..Default::default()
                                    });
                                    info!("Shutdown completed successfully");
                                }
                                Err(e) => {
                                    log_error!(e, "CLIENT", "Error setting up signal handlers");
                                    warn!("Signal handling error, attempting graceful shutdown anyway");
                                    let _ = connection_manager.graceful_shutdown().await;
                                    process::exit(1);
                                }
                            }
                        }
                        result = monitoring => {
                            if let Err(e) = result {
                                log_error!(e, "CLIENT", "Connection monitoring failed");
                                // Attempt cleanup before exit
                                let _ = connection_manager.graceful_shutdown().await;
                                process::exit(1);
                            }
                        }
                    }
                }
                Err(e) => {
                    log_error!(e, "CLIENT", "Failed to connect to server");
                    process::exit(1);
                }
            }

            Ok(())
        }
        Err(e) => {
            log_error!(e, "CLIENT", "Configuration error");
            process::exit(1);
        }
    }
}
