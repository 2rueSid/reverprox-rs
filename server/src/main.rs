use std::{fs::File, io::Write, path::Path, sync::Arc};

use bytes::Bytes;
use message::{InitializationMessage, MessageType};
use pem::Pem;
use quinn::{RecvStream, SendStream};
use log::{info, debug, error};
use shared::{
    init_logging,
    error::{ReverseProxyResult, ReverseProxyError, RegistrationError, ProtocolError, NetworkError},
    logging::*,
    log_error
};

mod config;
mod http;
mod server;

#[cfg(test)]
mod health_monitoring_tests;

/// Validate subdomain format according to DNS naming conventions
fn validate_subdomain(subdomain: &str) -> ReverseProxyResult<()> {
    if subdomain.is_empty() {
        return Err(ReverseProxyError::Registration(RegistrationError::InvalidSubdomain {
            subdomain: subdomain.to_string(),
            reason: "Subdomain cannot be empty".to_string(),
        }));
    }

    // Check for valid subdomain format (alphanumeric, hyphens, underscores)
    if !subdomain
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    {
        return Err(ReverseProxyError::Registration(RegistrationError::InvalidSubdomain {
            subdomain: subdomain.to_string(),
            reason: "Subdomain can only contain letters, numbers, hyphens, and underscores".to_string(),
        }));
    }

    // Check length constraints
    if subdomain.len() > 63 {
        return Err(ReverseProxyError::Registration(RegistrationError::InvalidSubdomain {
            subdomain: subdomain.to_string(),
            reason: "Subdomain cannot be longer than 63 characters".to_string(),
        }));
    }

    // Cannot start or end with hyphen
    if subdomain.starts_with('-') || subdomain.ends_with('-') {
        return Err(ReverseProxyError::Registration(RegistrationError::InvalidSubdomain {
            subdomain: subdomain.to_string(),
            reason: "Subdomain cannot start or end with a hyphen".to_string(),
        }));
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
    init_logging("SERVER");
    
    let config = config::Config::new();

    let (endpoint, server_cert) = server::make_server_endpoint(config.host)
        .map_err(|e| ReverseProxyError::Network(NetworkError::SocketError {
            reason: e.to_string(),
        }))?;

    let pem = Pem::new("CERTIFICATE", server_cert.to_vec());

    let cert_path = Path::new("examples/server_cert.pem");
    let mut file = File::create(&cert_path)
        .map_err(|e| ReverseProxyError::Network(NetworkError::IoError {
            reason: e.to_string(),
        }))?;
    file.write_all(pem::encode(&pem).as_bytes())
        .map_err(|e| ReverseProxyError::Network(NetworkError::IoError {
            reason: e.to_string(),
        }))?;

    info!("Saved server_cert to {}", cert_path.display());

    // Create shared connection registry
    let connection_registry = Arc::new(http::ConnectionRegistry::new());

    // Start HTTP listener
    let http_listener = http::HttpListener::new(
        config.http_bind_addr,
        Arc::clone(&connection_registry),
        config.request_timeout,
    );

    let _http_registry = Arc::clone(&connection_registry);
    tokio::spawn(async move {
        if let Err(e) = http_listener.start().await {
            error!("HTTP listener error: {}", e);
        }
    });

    // Start health monitoring
    let ping_manager = http::PingManager::new(
        Arc::clone(&connection_registry),
        config.health_check_interval,
        config.ping_timeout,
        config.failure_threshold,
    );

    let _ping_registry = Arc::clone(&connection_registry);
    tokio::spawn(async move {
        ping_manager.start_health_monitoring().await;
    });

    // Log server startup
    log_server_startup("Server started", &ServerStartupDetails {
        quic_addr: Some(config.host.to_string()),
        http_addr: Some(config.http_bind_addr.to_string()),
        max_connections: Some(1000), // Default max connections
    });

    info!("QUIC server listening on: {:?}", config.host);
    info!("HTTP server listening on: {:?}", config.http_bind_addr);

    // Handle QUIC connections
    loop {
        let connection = endpoint.accept().await.unwrap().await.unwrap();
        let registry = Arc::clone(&connection_registry);

        tokio::spawn(async move {
            let remote_addr = connection.remote_address();
            
            log_quic_connection("Incoming QUIC connection", &QuicConnectionDetails {
                remote_addr: Some(remote_addr.to_string()),
                ..Default::default()
            });

            if let Err(e) = handle_quic_connection(connection, registry).await {
                log_error!(e, "SERVER", &format!("Error handling QUIC connection from {}", remote_addr));
            }
        });
    }
}

async fn handle_quic_connection(
    connection: quinn::Connection,
    registry: Arc<http::ConnectionRegistry>,
) -> ReverseProxyResult<()> {
    let connection_remote = connection.remote_address();

    // Handle bidirectional streams
    while let Ok((send, recv)) = connection.accept_bi().await {
        let registry = Arc::clone(&registry);
        let connection_clone = connection.clone();

        tokio::spawn(async move {
            if let Err(e) = handle_quic_stream(send, recv, registry, connection_clone).await {
                log_error!(e, "SERVER", "Error handling QUIC stream");
            }
        });
    }

    // Connection closed, clean up any registered connections
    log_quic_connection("QUIC connection closed", &QuicConnectionDetails {
        remote_addr: Some(connection_remote.to_string()),
        ..Default::default()
    });
    
    // Note: We can't easily determine which connection ID was associated with this QUIC connection
    // without additional tracking. For now, connections will be cleaned up when streams fail.

    Ok(())
}

async fn handle_quic_stream(
    mut send: SendStream,
    mut recv: RecvStream,
    registry: Arc<http::ConnectionRegistry>,
    connection: quinn::Connection,
) -> ReverseProxyResult<()> {
    let buffer = recv.read_to_end(1024 * 1024).await
        .map_err(|e| ReverseProxyError::Network(NetworkError::IoError {
            reason: e.to_string(),
        }))?;

    if buffer.is_empty() {
        return Ok(());
    }

    let msg = message::Message::decode(&Bytes::from(buffer))
        .map_err(|e| ReverseProxyError::Protocol(ProtocolError::MessageDecodingError {
            reason: e.to_string(),
        }))?;

    debug!(
        "[server] received message: type={:?}, connection_id={}",
        msg.message_type, msg.connection_id
    );

    match msg.message_type {
        MessageType::Initial => {
            let payload = InitializationMessage::decode(&msg.payload)
                .map_err(|e| ReverseProxyError::Protocol(ProtocolError::MessageDecodingError {
                    reason: e.to_string(),
                }))?;
            debug!("Initialization message: {:?}", payload);

            // Extract subdomain from the initialization message
            let subdomain = payload.subdomain.clone();

            // Validate subdomain format
            if let Err(validation_error) = validate_subdomain(&subdomain) {
                log_error!(validation_error, "SERVER", &format!("Invalid subdomain '{}'", subdomain));
                let response = Bytes::from(format!("ERROR: {}", validation_error));
                send.write_all(&response).await
                    .map_err(|e| ReverseProxyError::Network(NetworkError::IoError {
                        reason: e.to_string(),
                    }))?;
                return Ok(());
            }

            // Register the connection
            match registry
                .register_connection(subdomain.clone(), msg.connection_id, connection.clone())
                .await
            {
                Ok(()) => {
                    log_client_registration("Client registered", &ClientRegistrationDetails {
                        connection_id: Some(msg.connection_id),
                        subdomain: Some(subdomain.clone()),
                        client_addr: Some(format!("{}:{}", payload.client_ip, payload.client_port)),
                        proxy_host: Some(payload.proxy_host.to_string()),
                        proxy_port: Some(payload.proxy_port),
                    });

                    // Send success response with public URL
                    let public_url = format!("http://{}.localhost:8080", subdomain);
                    let response = Bytes::from(format!("OK: {}", public_url));
                    send.write_all(&response).await
                        .map_err(|e| ReverseProxyError::Network(NetworkError::IoError {
                            reason: e.to_string(),
                        }))?;
                }
                Err(e) => {
                    error!("Failed to register subdomain '{}': {}", subdomain, e);

                    // Send error response
                    let response = Bytes::from(format!("ERROR: {}", e));
                    send.write_all(&response).await
                        .map_err(|e| ReverseProxyError::Network(NetworkError::IoError {
                            reason: e.to_string(),
                        }))?;
                }
            }
        }
        MessageType::Data => {
            // This would be a response from client to an HTTP request
            debug!(
                "Received data message from client: {} bytes",
                msg.payload.len()
            );
        }
        MessageType::Close => {
            log_connection_event("Client requested close", &ConnectionEventDetails {
                connection_id: Some(msg.connection_id),
                ..Default::default()
            });
            
            // Remove connection from registry by connection ID
            registry.remove_connection_by_id(msg.connection_id).await;
        }
        MessageType::Ping => {
            debug!("Received ping from client");
            
            log_health_check("Ping received from client", &HealthCheckDetails {
                connection_id: Some(msg.connection_id),
                status: "healthy".to_string(),
                ..Default::default()
            });
            
            // Note: Pong response is handled by the client's ping response mechanism
            // The client sends ping responses on separate streams, not expecting a response here
        }
    }

    send.finish()
        .map_err(|e| ReverseProxyError::Network(NetworkError::IoError {
            reason: e.to_string(),
        }))?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_subdomain() {
        // Valid subdomains
        assert!(validate_subdomain("api").is_ok());
        assert!(validate_subdomain("my-app").is_ok());
        assert!(validate_subdomain("app123").is_ok());
        assert!(validate_subdomain("test_env").is_ok());
        assert!(validate_subdomain("a").is_ok());

        // Invalid subdomains
        assert!(validate_subdomain("").is_err());
        assert!(validate_subdomain("-api").is_err());
        assert!(validate_subdomain("api-").is_err());
        assert!(validate_subdomain("api.com").is_err());
        assert!(validate_subdomain("api@test").is_err());
        assert!(validate_subdomain(&"a".repeat(64)).is_err());

        // Test error messages
        let empty_error = validate_subdomain("").unwrap_err();
        assert!(matches!(empty_error, ReverseProxyError::Registration(RegistrationError::InvalidSubdomain { .. })));
        
        let hyphen_error = validate_subdomain("-api").unwrap_err();
        assert!(matches!(hyphen_error, ReverseProxyError::Registration(RegistrationError::InvalidSubdomain { .. })));
        
        let special_char_error = validate_subdomain("api@test").unwrap_err();
        assert!(matches!(special_char_error, ReverseProxyError::Registration(RegistrationError::InvalidSubdomain { .. })));
        
        let length_error = validate_subdomain(&"a".repeat(64)).unwrap_err();
        assert!(matches!(length_error, ReverseProxyError::Registration(RegistrationError::InvalidSubdomain { .. })));
    }
}
