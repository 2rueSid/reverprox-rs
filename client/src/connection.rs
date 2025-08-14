use bytes::Bytes;
use log::{debug, info, warn};
use message::{InitializationMessage, Message, MessageType};
use quinn::{ClientConfig, Connection, Endpoint};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use shared::{
    error::{
        ConfigError, ConnectionError, NetworkError, ProtocolError, ReverseProxyError,
        ReverseProxyResult,
    },
    log_error, log_warning,
    logging::{format_duration, *},
};
use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

use crate::config::ClientConfig as AppClientConfig;

/// Manages QUIC connection to the server with health monitoring and reconnection
pub struct ConnectionManager {
    config: AppClientConfig,
    connection: Option<Connection>,
    connection_id: Option<Uuid>,
    endpoint: Option<Endpoint>,
    last_ping: Option<Instant>,
    reconnect_attempts: u32,
    max_reconnect_attempts: u32,
    base_reconnect_delay: Duration,
    max_reconnect_delay: Duration,
}

impl ConnectionManager {
    pub fn new(config: AppClientConfig) -> Self {
        Self {
            max_reconnect_attempts: config.reconnect_attempts,
            base_reconnect_delay: config.reconnect_delay,
            max_reconnect_delay: Duration::from_secs(300), // 5 minutes max
            config,
            connection: None,
            connection_id: None,
            endpoint: None,
            last_ping: None,
            reconnect_attempts: 0,
        }
    }

    /// Initialize the QUIC endpoint
    pub async fn initialize(&mut self) -> ReverseProxyResult<()> {
        debug!("Initializing QUIC endpoint");
        let endpoint = self.create_endpoint().await?;
        self.endpoint = Some(endpoint);
        info!("QUIC endpoint initialized successfully");
        Ok(())
    }

    /// Connect to the server and register the client
    pub async fn connect(&mut self) -> ReverseProxyResult<String> {
        if self.endpoint.is_none() {
            return Err(ReverseProxyError::Configuration(
                ConfigError::MissingRequiredConfig {
                    key: "endpoint".to_string(),
                },
            ));
        }

        debug!("Establishing QUIC connection to server");
        let connection = self.establish_quic_connection().await?;
        let connection_id = Uuid::new_v4();

        log_connection_event(
            "QUIC connection established",
            &ConnectionEventDetails {
                connection_id: Some(connection_id),
                endpoint: Some(self.config.server_endpoint.to_string()),
                ..Default::default()
            },
        );

        // Send initialization message
        debug!("Sending initialization message");
        let public_url = self
            .send_initialization_message(&connection, connection_id)
            .await?;

        self.connection = Some(connection);
        self.connection_id = Some(connection_id);
        self.reconnect_attempts = 0; // Reset on successful connection

        log_client_registration(
            "Client registered successfully",
            &ClientRegistrationDetails {
                connection_id: Some(connection_id),
                subdomain: Some(self.config.subdomain.clone()),
                proxy_host: Some("127.0.0.1".to_string()),
                proxy_port: Some(self.config.local_port),
                ..Default::default()
            },
        );

        info!(
            "Successfully connected to server. Public URL: {}",
            public_url
        );
        Ok(public_url)
    }

    /// Start the connection monitoring and reconnection loop
    pub async fn start_monitoring(&mut self) -> ReverseProxyResult<()> {
        debug!("Starting connection monitoring");

        loop {
            if let Some(connection) = &self.connection {
                // Check if connection is still alive
                if let Some(close_reason) = connection.close_reason() {
                    warn!("Connection closed: {:?}", close_reason);

                    log_connection_event(
                        "Connection lost",
                        &ConnectionEventDetails {
                            connection_id: self.connection_id,
                            endpoint: Some(self.config.server_endpoint.to_string()),
                            ..Default::default()
                        },
                    );

                    self.connection = None;
                    self.connection_id = None;

                    if let Err(e) = self.attempt_reconnection().await {
                        log_error!(e, "CLIENT", "Reconnection failed");
                        if self.reconnect_attempts >= self.max_reconnect_attempts {
                            return Err(ReverseProxyError::Connection(
                                ConnectionError::MaxReconnectAttemptsExceeded {
                                    attempts: self.max_reconnect_attempts,
                                },
                            ));
                        }
                    }
                } else {
                    // Listen for incoming messages (ping, close, etc.)
                    if let Err(e) = self.check_incoming_messages().await {
                        debug!("Error checking incoming messages: {}", e);
                    }
                }
            } else {
                // No connection, attempt to reconnect
                if let Err(e) = self.attempt_reconnection().await {
                    log_error!(e, "CLIENT", "Reconnection failed");
                    if self.reconnect_attempts >= self.max_reconnect_attempts {
                        return Err(ReverseProxyError::Connection(
                            ConnectionError::MaxReconnectAttemptsExceeded {
                                attempts: self.max_reconnect_attempts,
                            },
                        ));
                    }
                }
            }

            // Sleep before next check
            sleep(Duration::from_secs(5)).await;
        }
    }

    /// Check for incoming messages (ping, close, etc.) with timeout
    async fn check_incoming_messages(&mut self) -> ReverseProxyResult<()> {
        if let Some(connection) = &self.connection {
            // Try to accept incoming streams with a short timeout
            let accept_result = timeout(Duration::from_millis(100), connection.accept_bi()).await;

            if let Ok(Ok((mut send_stream, mut recv_stream))) = accept_result {
                // Read message with timeout
                let read_result =
                    timeout(Duration::from_secs(5), recv_stream.read_to_end(1024)).await;

                if let Ok(Ok(buffer)) = read_result {
                    if let Ok(message) = Message::decode(&Bytes::from(buffer)) {
                        match message.message_type {
                            MessageType::Ping => {
                                debug!("Received ping from server");
                                if let Err(e) = self
                                    .handle_ping_message_on_stream(message, &mut send_stream)
                                    .await
                                {
                                    log_error!(e, "CLIENT", "Error handling ping message");
                                }
                            }
                            MessageType::Data => {
                                debug!("Received HTTP request from server");
                                if let Err(e) = self
                                    .handle_http_request_message(message, &mut send_stream)
                                    .await
                                {
                                    log_error!(e, "CLIENT", "Error handling HTTP request");
                                }
                            }
                            MessageType::Close => {
                                info!("Received close message from server");
                                if let Err(e) = self.handle_close_message(message).await {
                                    log_error!(e, "CLIENT", "Error handling close message");
                                }
                                return Err(ReverseProxyError::Connection(
                                    ConnectionError::ConnectionLost {
                                        reason: "Server requested connection close".to_string(),
                                    },
                                ));
                            }
                            _ => {
                                debug!("Received message type: {:?}", message.message_type);
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Handle incoming HTTP request messages and forward to local service
    async fn handle_http_request_message(
        &self,
        message: Message,
        send_stream: &mut quinn::SendStream,
    ) -> ReverseProxyResult<()> {
        if let Some(connection_id) = self.connection_id {
            if message.connection_id == connection_id && message.message_type == MessageType::Data {
                debug!("Processing HTTP request: {} bytes", message.payload.len());

                // Forward the raw HTTP request to the local service
                let local_addr = format!("127.0.0.1:{}", self.config.local_port);

                match self
                    .forward_to_local_service(&message.payload, &local_addr)
                    .await
                {
                    Ok(response_bytes) => {
                        // Store length before moving the bytes
                        let response_len = response_bytes.len();

                        // Send the response back to the server
                        let response_message =
                            Message::new(MessageType::Data, connection_id, response_bytes);

                        send_stream
                            .write_all(&response_message.encode())
                            .await
                            .map_err(|e| {
                                ReverseProxyError::Network(NetworkError::IoError {
                                    reason: e.to_string(),
                                })
                            })?;

                        send_stream.finish().map_err(|e| {
                            ReverseProxyError::Network(NetworkError::IoError {
                                reason: e.to_string(),
                            })
                        })?;

                        debug!("HTTP response sent back to server: {} bytes", response_len);
                        Ok(())
                    }
                    Err(e) => {
                        // Send error response back to server
                        let error_response = self.create_error_response(502, "Bad Gateway").await;
                        let error_message =
                            Message::new(MessageType::Data, connection_id, error_response);

                        let _ = send_stream.write_all(&error_message.encode()).await;
                        let _ = send_stream.finish();

                        log_error!(e, "CLIENT", "Failed to forward request to local service");
                        Err(e)
                    }
                }
            } else {
                Err(ReverseProxyError::Protocol(
                    ProtocolError::InvalidMessageFormat {
                        reason: "Invalid HTTP request message".to_string(),
                    },
                ))
            }
        } else {
            Err(ReverseProxyError::Connection(
                ConnectionError::ConnectionLost {
                    reason: "No connection ID available".to_string(),
                },
            ))
        }
    }

    /// Handle incoming ping messages and respond with pong on the same stream
    pub async fn handle_ping_message_on_stream(
        &self,
        message: Message,
        send_stream: &mut quinn::SendStream,
    ) -> ReverseProxyResult<()> {
        if let Some(connection_id) = self.connection_id {
            if message.connection_id == connection_id && message.message_type == MessageType::Ping {
                // Send pong response on the same stream
                let pong_message = Message::new(
                    MessageType::Ping, // Using Ping type for pong response as per protocol
                    connection_id,
                    Bytes::from_static(b"pong"),
                );

                send_stream
                    .write_all(&pong_message.encode())
                    .await
                    .map_err(|e| {
                        ReverseProxyError::Network(NetworkError::IoError {
                            reason: e.to_string(),
                        })
                    })?;
                send_stream.finish().map_err(|e| {
                    ReverseProxyError::Network(NetworkError::IoError {
                        reason: e.to_string(),
                    })
                })?;

                debug!("Sent pong response to server on same stream");

                log_health_check(
                    "Ping response sent",
                    &HealthCheckDetails {
                        connection_id: Some(connection_id),
                        status: "healthy".to_string(),
                        ..Default::default()
                    },
                );

                return Ok(());
            }
        }

        Err(ReverseProxyError::Connection(
            ConnectionError::ConnectionLost {
                reason: "Cannot handle ping message: invalid connection state or message mismatch"
                    .to_string(),
            },
        ))
    }

    /// Handle incoming ping messages and respond with pong (legacy method for backward compatibility)
    pub async fn handle_ping_message(&self, message: Message) -> ReverseProxyResult<()> {
        if let Some(connection) = &self.connection {
            if let Some(connection_id) = self.connection_id {
                if message.connection_id == connection_id
                    && message.message_type == MessageType::Ping
                {
                    // Send pong response
                    let pong_message = Message::new(
                        MessageType::Ping, // Using Ping type for pong response as per protocol
                        connection_id,
                        Bytes::from_static(b"pong"),
                    );

                    let (mut send_stream, _) = connection.open_bi().await.map_err(|e| {
                        ReverseProxyError::Connection(ConnectionError::QuicError {
                            reason: e.to_string(),
                        })
                    })?;
                    send_stream
                        .write_all(&pong_message.encode())
                        .await
                        .map_err(|e| {
                            ReverseProxyError::Network(NetworkError::IoError {
                                reason: e.to_string(),
                            })
                        })?;
                    send_stream.finish().map_err(|e| {
                        ReverseProxyError::Network(NetworkError::IoError {
                            reason: e.to_string(),
                        })
                    })?;

                    debug!("Sent pong response to server");

                    log_health_check(
                        "Ping response sent",
                        &HealthCheckDetails {
                            connection_id: Some(connection_id),
                            status: "healthy".to_string(),
                            ..Default::default()
                        },
                    );

                    return Ok(());
                }
            }
        }

        Err(ReverseProxyError::Connection(
            ConnectionError::ConnectionLost {
                reason: "No active connection for ping response".to_string(),
            },
        ))
    }

    /// Get the current connection
    pub fn get_connection(&self) -> Option<&Connection> {
        self.connection.as_ref()
    }

    /// Get the current connection ID
    pub fn get_connection_id(&self) -> Option<Uuid> {
        self.connection_id
    }

    /// Perform graceful shutdown with proper resource cleanup
    pub async fn graceful_shutdown(&mut self) -> ReverseProxyResult<()> {
        info!("Initiating graceful shutdown...");

        let start_time = Instant::now();

        // Send close message to server
        if let Err(e) = self.send_close_message().await {
            log_warning!("Failed to send close message", "CLIENT", &e.to_string());
        }

        // Clean up connection and resources
        self.cleanup_connection().await?;

        let cleanup_time = start_time.elapsed();

        log_shutdown_event(
            "Graceful shutdown completed",
            &ShutdownDetails {
                graceful: true,
                cleanup_time_ms: Some(cleanup_time.as_millis() as u64),
                ..Default::default()
            },
        );

        info!(
            "Graceful shutdown completed in {}",
            format_duration(cleanup_time)
        );
        Ok(())
    }

    /// Send close message to notify server of shutdown
    async fn send_close_message(&self) -> ReverseProxyResult<()> {
        if let Some(connection) = &self.connection {
            if let Some(connection_id) = self.connection_id {
                let close_message = Message::new(
                    MessageType::Close,
                    connection_id,
                    Bytes::from_static(b"client_shutdown"),
                );

                // Use timeout to prevent hanging
                let send_result = timeout(Duration::from_secs(5), async {
                    let (mut send_stream, _) = connection.open_bi().await?;
                    send_stream.write_all(&close_message.encode()).await?;
                    send_stream.finish()?;
                    Ok::<(), anyhow::Error>(())
                })
                .await;

                match send_result {
                    Ok(Ok(())) => {
                        debug!("Close message sent to server");
                        Ok(())
                    }
                    Ok(Err(e)) => {
                        let error = ReverseProxyError::Network(NetworkError::IoError {
                            reason: e.to_string(),
                        });
                        log_error!(error, "CLIENT", "Error sending close message");
                        Err(error)
                    }
                    Err(_) => {
                        let error =
                            ReverseProxyError::Connection(ConnectionError::ConnectionTimeout {
                                timeout_secs: 5,
                            });
                        log_error!(error, "CLIENT", "Timeout sending close message");
                        Err(error)
                    }
                }
            } else {
                Err(ReverseProxyError::Connection(
                    ConnectionError::ConnectionLost {
                        reason: "No connection ID available".to_string(),
                    },
                ))
            }
        } else {
            Err(ReverseProxyError::Connection(
                ConnectionError::ConnectionLost {
                    reason: "No active connection".to_string(),
                },
            ))
        }
    }

    /// Forward raw HTTP request to local service and get response
    async fn forward_to_local_service(
        &self,
        raw_http_request: &Bytes,
        local_addr: &str,
    ) -> ReverseProxyResult<Bytes> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpStream;

        // Connect to local service
        let mut stream = TcpStream::connect(local_addr).await.map_err(|e| {
            ReverseProxyError::Network(NetworkError::SocketError {
                reason: format!(
                    "Failed to connect to local service at {}: {}",
                    local_addr, e
                ),
            })
        })?;

        // Send the raw HTTP request
        stream.write_all(raw_http_request).await.map_err(|e| {
            ReverseProxyError::Network(NetworkError::IoError {
                reason: format!("Failed to send request to local service: {}", e),
            })
        })?;

        // Read the response
        let mut response_buffer = Vec::new();
        stream
            .read_to_end(&mut response_buffer)
            .await
            .map_err(|e| {
                ReverseProxyError::Network(NetworkError::IoError {
                    reason: format!("Failed to read response from local service: {}", e),
                })
            })?;

        if response_buffer.is_empty() {
            return Err(ReverseProxyError::Network(NetworkError::IoError {
                reason: "Empty response from local service".to_string(),
            }));
        }

        Ok(Bytes::from(response_buffer))
    }

    /// Create an HTTP error response
    async fn create_error_response(&self, status_code: u16, reason_phrase: &str) -> Bytes {
        let response = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
            status_code,
            reason_phrase,
            reason_phrase.len(),
            reason_phrase
        );
        Bytes::from(response)
    }

    /// Clean up QUIC connection and all associated resources
    async fn cleanup_connection(&mut self) -> ReverseProxyResult<()> {
        debug!("Cleaning up connection resources...");

        let connection_id = self.connection_id;
        let subdomain = self.config.subdomain.clone();

        // Close QUIC connection gracefully
        if let Some(connection) = &self.connection {
            connection.close(0u32.into(), b"client_shutdown");

            // Wait for connection to close gracefully with timeout
            let close_result = timeout(Duration::from_secs(5), connection.closed()).await;

            match close_result {
                Ok(_) => debug!("QUIC connection closed gracefully"),
                Err(_) => warn!("Timeout waiting for connection to close"),
            }
        }

        // Clean up endpoint
        if let Some(endpoint) = &self.endpoint {
            endpoint.close(0u32.into(), b"client_shutdown");

            // Wait for endpoint to close with timeout
            let endpoint_result = timeout(Duration::from_secs(2), endpoint.wait_idle()).await;

            match endpoint_result {
                Ok(()) => debug!("QUIC endpoint closed gracefully"),
                Err(_) => warn!("Timeout waiting for endpoint to close"),
            }
        }

        // Reset internal state
        self.connection = None;
        self.connection_id = None;
        self.endpoint = None;
        self.last_ping = None;
        self.reconnect_attempts = 0;

        log_connection_cleanup(
            "Connection cleanup completed",
            &ConnectionCleanupDetails {
                connection_id,
                subdomain: Some(subdomain),
                reason: Some("graceful_shutdown".to_string()),
                ..Default::default()
            },
        );

        debug!("Connection cleanup completed");
        Ok(())
    }

    /// Force cleanup without waiting for graceful shutdown
    pub fn force_cleanup(&mut self) {
        warn!("Performing force cleanup...");

        let connection_id = self.connection_id;
        let subdomain = self.config.subdomain.clone();

        // Immediately reset all state
        self.connection = None;
        self.connection_id = None;
        self.endpoint = None;
        self.last_ping = None;
        self.reconnect_attempts = 0;

        log_connection_cleanup(
            "Force cleanup completed",
            &ConnectionCleanupDetails {
                connection_id,
                subdomain: Some(subdomain),
                reason: Some("force_cleanup".to_string()),
                ..Default::default()
            },
        );

        warn!("Force cleanup completed");
    }

    /// Handle incoming Close messages from server
    pub async fn handle_close_message(&mut self, message: Message) -> ReverseProxyResult<()> {
        if let Some(connection_id) = self.connection_id {
            if message.connection_id == connection_id && message.message_type == MessageType::Close
            {
                let close_reason = String::from_utf8_lossy(&message.payload);
                info!("Received close message from server: {}", close_reason);

                log_connection_event(
                    "Server requested close",
                    &ConnectionEventDetails {
                        connection_id: Some(connection_id),
                        ..Default::default()
                    },
                );

                // Perform cleanup
                self.cleanup_connection().await?;

                return Ok(());
            }
        }

        Err(ReverseProxyError::Connection(
            ConnectionError::ConnectionIdMismatch {
                expected: self
                    .connection_id
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                actual: message.connection_id.to_string(),
            },
        ))
    }

    /// Attempt reconnection with exponential backoff
    async fn attempt_reconnection(&mut self) -> ReverseProxyResult<()> {
        self.reconnect_attempts += 1;

        if self.reconnect_attempts > self.max_reconnect_attempts {
            return Err(ReverseProxyError::Connection(
                ConnectionError::MaxReconnectAttemptsExceeded {
                    attempts: self.max_reconnect_attempts,
                },
            ));
        }

        let delay = self.calculate_backoff_delay();
        let reason = "Connection lost or failed";

        log_reconnection_attempt(
            self.reconnect_attempts,
            self.max_reconnect_attempts,
            delay.as_secs(),
            reason,
        );

        sleep(delay).await;

        match self.connect().await {
            Ok(public_url) => {
                log_reconnection_success(self.reconnect_attempts, &public_url);
                Ok(())
            }
            Err(e) => {
                log_error!(
                    e,
                    "CLIENT",
                    &format!("Reconnection attempt {} failed", self.reconnect_attempts)
                );
                Err(e)
            }
        }
    }

    /// Calculate exponential backoff delay with jitter
    fn calculate_backoff_delay(&self) -> Duration {
        let base_delay_secs = self.base_reconnect_delay.as_secs();
        let exponential_delay =
            base_delay_secs * (2_u64.pow(self.reconnect_attempts.saturating_sub(1)));
        let capped_delay = exponential_delay.min(self.max_reconnect_delay.as_secs());

        // Add jitter (±25%)
        let jitter_range = capped_delay / 4; // 25% of the delay
        let jitter = fastrand::u64(0..=jitter_range * 2).saturating_sub(jitter_range);
        let final_delay = capped_delay.saturating_add(jitter);

        Duration::from_secs(final_delay)
    }

    /// Create QUIC endpoint with TLS configuration
    async fn create_endpoint(&self) -> ReverseProxyResult<Endpoint> {
        let mut endpoint =
            Endpoint::client("0.0.0.0:0".parse().map_err(|e: std::net::AddrParseError| {
                ReverseProxyError::Network(NetworkError::SocketError {
                    reason: e.to_string(),
                })
            })?)?;

        let client_config = if let Some(cert_path) = &self.config.server_cert_path {
            // Use custom certificate
            debug!("Loading custom certificate from: {:?}", cert_path);
            let cert_der = std::fs::read(cert_path).map_err(|_e| {
                ReverseProxyError::Configuration(ConfigError::CertificateNotFound {
                    path: cert_path.to_string_lossy().to_string(),
                })
            })?;
            let cert = CertificateDer::from(cert_der);

            let mut root_store = rustls::RootCertStore::empty();
            root_store.add(cert).map_err(|e| {
                ReverseProxyError::Configuration(ConfigError::InvalidTlsCertificate {
                    reason: e.to_string(),
                })
            })?;

            let tls_config = rustls::ClientConfig::builder()
                .with_root_certificates(root_store)
                .with_no_client_auth();

            ClientConfig::new(Arc::new(
                quinn::crypto::rustls::QuicClientConfig::try_from(tls_config).map_err(|e| {
                    ReverseProxyError::Network(NetworkError::TlsError {
                        reason: e.to_string(),
                    })
                })?,
            ))
        } else {
            // Use default configuration (accepts self-signed certificates for local testing)
            debug!("Using default TLS configuration (accepts self-signed certificates)");
            let crypto = rustls::ClientConfig::builder()
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(AcceptAnyCertificate))
                .with_no_client_auth();

            ClientConfig::new(Arc::new(
                quinn::crypto::rustls::QuicClientConfig::try_from(crypto).map_err(|e| {
                    ReverseProxyError::Network(NetworkError::TlsError {
                        reason: e.to_string(),
                    })
                })?,
            ))
        };

        endpoint.set_default_client_config(client_config);
        Ok(endpoint)
    }

    /// Establish QUIC connection to server
    async fn establish_quic_connection(&self) -> ReverseProxyResult<Connection> {
        let endpoint = self.endpoint.as_ref().unwrap();

        let server_name = if self.config.local_mode {
            "localhost"
        } else {
            // Extract hostname from server endpoint
            "localhost" // Simplified for now
        };

        let connecting = endpoint
            .connect(self.config.server_endpoint, server_name)
            .map_err(|_e| {
                ReverseProxyError::Connection(ConnectionError::ServerUnreachable {
                    endpoint: self.config.server_endpoint.to_string(),
                })
            })?;

        let connection = timeout(Duration::from_secs(10), connecting)
            .await
            .map_err(|_| {
                ReverseProxyError::Connection(ConnectionError::ConnectionTimeout {
                    timeout_secs: 10,
                })
            })?
            .map_err(|e| {
                ReverseProxyError::Connection(ConnectionError::QuicError {
                    reason: e.to_string(),
                })
            })?;

        Ok(connection)
    }

    /// Send initialization message to server
    async fn send_initialization_message(
        &self,
        connection: &Connection,
        connection_id: Uuid,
    ) -> ReverseProxyResult<String> {
        let client_addr = connection
            .local_ip()
            .map(|ip| SocketAddr::new(ip, 0))
            .unwrap_or_else(|| "127.0.0.1:0".parse().unwrap());

        let proxy_addr = SocketAddr::new(
            "127.0.0.1".parse().map_err(|e: std::net::AddrParseError| {
                ReverseProxyError::Configuration(ConfigError::InvalidConfigValue {
                    key: "proxy_host".to_string(),
                    value: "127.0.0.1".to_string(),
                    reason: e.to_string(),
                })
            })?,
            self.config.local_port,
        );

        let init_message =
            InitializationMessage::new(client_addr, proxy_addr, self.config.subdomain.clone())
                .map_err(|e| {
                    ReverseProxyError::Configuration(ConfigError::InvalidConfigValue {
                        key: "initialization_message".to_string(),
                        value: "message_creation".to_string(),
                        reason: e.to_string(),
                    })
                })?;

        let message = Message::new(MessageType::Initial, connection_id, init_message.encode());

        let (mut send_stream, mut recv_stream) = connection.open_bi().await.map_err(|e| {
            ReverseProxyError::Connection(ConnectionError::QuicError {
                reason: e.to_string(),
            })
        })?;

        send_stream
            .write_all(&message.encode())
            .await
            .map_err(|e| {
                ReverseProxyError::Network(NetworkError::IoError {
                    reason: e.to_string(),
                })
            })?;

        send_stream.finish().map_err(|e| {
            ReverseProxyError::Network(NetworkError::IoError {
                reason: e.to_string(),
            })
        })?;

        // Wait for server response
        let response_buffer = timeout(Duration::from_secs(10), recv_stream.read_to_end(1024))
            .await
            .map_err(|_| {
                ReverseProxyError::Connection(ConnectionError::ConnectionTimeout {
                    timeout_secs: 10,
                })
            })?
            .map_err(|e| {
                ReverseProxyError::Network(NetworkError::IoError {
                    reason: e.to_string(),
                })
            })?;

        let response = String::from_utf8(response_buffer).map_err(|e| {
            ReverseProxyError::Network(NetworkError::IoError {
                reason: format!("Invalid UTF-8 response: {}", e),
            })
        })?;

        if response.starts_with("OK:") {
            let public_url = response[3..].trim().to_string();
            debug!("Server registration successful: {}", public_url);
            Ok(public_url)
        } else if response.starts_with("ERROR:") {
            let error_msg = &response[6..];
            if error_msg.contains("already in use") || error_msg.contains("conflict") {
                Err(ReverseProxyError::Connection(
                    ConnectionError::SubdomainConflict {
                        subdomain: self.config.subdomain.clone(),
                    },
                ))
            } else {
                Err(ReverseProxyError::Connection(
                    ConnectionError::AuthenticationFailed {
                        reason: error_msg.to_string(),
                    },
                ))
            }
        } else {
            Err(ReverseProxyError::Connection(ConnectionError::QuicError {
                reason: format!("Unexpected server response: {}", response),
            }))
        }
    }
}

/// Certificate verifier that accepts any certificate (for local testing)
#[derive(Debug)]
struct AcceptAnyCertificate;

impl rustls::client::danger::ServerCertVerifier for AcceptAnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![
            rustls::SignatureScheme::RSA_PKCS1_SHA1,
            rustls::SignatureScheme::ECDSA_SHA1_Legacy,
            rustls::SignatureScheme::RSA_PKCS1_SHA256,
            rustls::SignatureScheme::ECDSA_NISTP256_SHA256,
            rustls::SignatureScheme::RSA_PKCS1_SHA384,
            rustls::SignatureScheme::ECDSA_NISTP384_SHA384,
            rustls::SignatureScheme::RSA_PKCS1_SHA512,
            rustls::SignatureScheme::ECDSA_NISTP521_SHA512,
            rustls::SignatureScheme::RSA_PSS_SHA256,
            rustls::SignatureScheme::RSA_PSS_SHA384,
            rustls::SignatureScheme::RSA_PSS_SHA512,
            rustls::SignatureScheme::ED25519,
            rustls::SignatureScheme::ED448,
        ]
    }
}
#[cfg(test)]
mod shutdown_tests {
    use super::*;
    use std::time::Duration;

    fn create_test_config() -> AppClientConfig {
        AppClientConfig {
            server_endpoint: "127.0.0.1:9003".parse().unwrap(),
            local_port: 3000,
            subdomain: "test".to_string(),
            server_cert_path: None,
            reconnect_attempts: 3,
            reconnect_delay: Duration::from_secs(1),
            local_mode: true,
        }
    }

    #[tokio::test]
    async fn test_graceful_shutdown_without_connection() {
        let config = create_test_config();
        let mut manager = ConnectionManager::new(config);

        // Test graceful shutdown without active connection
        let result = manager.graceful_shutdown().await;

        // Should handle gracefully even without connection
        assert!(result.is_ok());
        assert!(manager.connection.is_none());
        assert!(manager.connection_id.is_none());
    }

    #[tokio::test]
    async fn test_force_cleanup() {
        let config = create_test_config();
        let mut manager = ConnectionManager::new(config);

        // Set up some state manually without initializing endpoint
        manager.connection_id = Some(Uuid::new_v4());
        manager.last_ping = Some(Instant::now());
        manager.reconnect_attempts = 5;

        // Force cleanup should reset all state
        manager.force_cleanup();

        assert!(manager.connection.is_none());
        assert!(manager.connection_id.is_none());
        assert!(manager.endpoint.is_none());
        assert!(manager.last_ping.is_none());
        assert_eq!(manager.reconnect_attempts, 0);
    }

    #[tokio::test]
    async fn test_close_message_handling() {
        let config = create_test_config();
        let mut manager = ConnectionManager::new(config);

        // Create a mock close message
        let connection_id = Uuid::new_v4();
        let close_message = Message::new(
            MessageType::Close,
            connection_id,
            Bytes::from_static(b"server_shutdown"),
        );

        // Set up manager state
        manager.connection_id = Some(connection_id);

        // Handle close message should trigger cleanup
        let result = manager.handle_close_message(close_message).await;

        assert!(result.is_ok());
        assert!(manager.connection.is_none());
        assert!(manager.connection_id.is_none());
    }

    #[tokio::test]
    async fn test_send_close_message_without_connection() {
        let config = create_test_config();
        let manager = ConnectionManager::new(config);

        // Attempt to send close message without connection
        let result = manager.send_close_message().await;

        // Should return error gracefully
        assert!(result.is_err());
        let error = result.unwrap_err();
        assert!(matches!(
            error,
            ReverseProxyError::Connection(ConnectionError::ConnectionLost { .. })
        ));
    }

    #[tokio::test]
    async fn test_cleanup_connection_state_reset() {
        let config = create_test_config();
        let mut manager = ConnectionManager::new(config);

        // Set up some state
        manager.connection_id = Some(Uuid::new_v4());
        manager.last_ping = Some(Instant::now());
        manager.reconnect_attempts = 5;

        // Cleanup should reset all state
        let result = manager.cleanup_connection().await;

        assert!(result.is_ok());
        assert!(manager.connection.is_none());
        assert!(manager.connection_id.is_none());
        assert!(manager.endpoint.is_none());
        assert!(manager.last_ping.is_none());
        assert_eq!(manager.reconnect_attempts, 0);
    }

    #[tokio::test]
    async fn test_shutdown_timeout_handling() {
        let config = create_test_config();
        let mut manager = ConnectionManager::new(config);

        // Test that shutdown completes even with timeouts
        let start_time = Instant::now();
        let result = manager.graceful_shutdown().await;
        let elapsed = start_time.elapsed();

        // Should complete quickly since no real connection
        assert!(result.is_ok());
        assert!(elapsed < Duration::from_secs(10));
    }

    #[tokio::test]
    async fn test_invalid_close_message() {
        let config = create_test_config();
        let mut manager = ConnectionManager::new(config);

        // Create close message with wrong connection ID
        let wrong_connection_id = Uuid::new_v4();
        let correct_connection_id = Uuid::new_v4();

        manager.connection_id = Some(correct_connection_id);

        let close_message = Message::new(
            MessageType::Close,
            wrong_connection_id,
            Bytes::from_static(b"server_shutdown"),
        );

        // Should reject invalid close message
        let result = manager.handle_close_message(close_message).await;
        assert!(result.is_err());
        let error = result.unwrap_err();
        assert!(matches!(
            error,
            ReverseProxyError::Connection(ConnectionError::ConnectionIdMismatch { .. })
        ));

        // State should remain unchanged
        assert_eq!(manager.connection_id, Some(correct_connection_id));
    }

    #[tokio::test]
    async fn test_multiple_shutdown_calls() {
        let config = create_test_config();
        let mut manager = ConnectionManager::new(config);

        // Multiple shutdown calls should be safe
        let result1 = manager.graceful_shutdown().await;
        let result2 = manager.graceful_shutdown().await;
        let result3 = manager.graceful_shutdown().await;

        assert!(result1.is_ok());
        assert!(result2.is_ok());
        assert!(result3.is_ok());
    }

    #[tokio::test]
    async fn test_shutdown_during_reconnection() {
        let config = create_test_config();
        let mut manager = ConnectionManager::new(config);

        // Set reconnection state
        manager.reconnect_attempts = 2;

        // Shutdown should work even during reconnection attempts
        let result = manager.graceful_shutdown().await;

        assert!(result.is_ok());
        assert_eq!(manager.reconnect_attempts, 0);
    }
}
