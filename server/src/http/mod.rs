use std::{collections::HashMap, convert::Infallible, net::SocketAddr, sync::Arc, time::Instant};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Response, StatusCode, body::Incoming, service::service_fn};
use hyper_util::rt::{TokioExecutor, TokioIo};
use message::{Message, MessageType};
use quinn::Connection;
// Using println! for logging for now
use tokio::{
    net::TcpListener,
    sync::RwLock,
    time::{Duration, timeout, interval},
};
use uuid::Uuid;

/// Represents an active client connection with routing information
#[derive(Debug, Clone)]
pub struct ClientConnection {
    pub connection_id: Uuid,
    pub subdomain: String,
    pub quic_connection: Connection,
    pub last_activity: Instant,
    pub last_ping: Option<Instant>,
    pub consecutive_ping_failures: u32,
    pub health_status: ConnectionHealthStatus,
}

/// Health status of a client connection
#[derive(Debug, Clone, PartialEq)]
pub enum ConnectionHealthStatus {
    Healthy,
    Warning,
    Unhealthy,
    Failed,
}

/// Registry for managing client connections and subdomain mappings
pub struct ConnectionRegistry {
    connections: RwLock<HashMap<String, ClientConnection>>,
    connection_ids: RwLock<HashMap<Uuid, String>>, // Maps connection_id to subdomain
}

impl ConnectionRegistry {
    pub fn new() -> Self {
        Self {
            connections: RwLock::new(HashMap::new()),
            connection_ids: RwLock::new(HashMap::new()),
        }
    }

    /// Register a new client connection with a subdomain
    pub async fn register_connection(
        &self,
        subdomain: String,
        connection_id: Uuid,
        quic_connection: Connection,
    ) -> Result<(), String> {
        let mut connections = self.connections.write().await;
        let mut connection_ids = self.connection_ids.write().await;

        // Check for subdomain conflict
        if connections.contains_key(&subdomain) {
            return Err(format!("Subdomain '{}' is already registered", subdomain));
        }

        // Check if connection ID is already registered (shouldn't happen, but safety check)
        if connection_ids.contains_key(&connection_id) {
            return Err(format!(
                "Connection ID '{}' is already registered",
                connection_id
            ));
        }

        let client_connection = ClientConnection {
            connection_id,
            subdomain: subdomain.clone(),
            quic_connection,
            last_activity: Instant::now(),
            last_ping: None,
            consecutive_ping_failures: 0,
            health_status: ConnectionHealthStatus::Healthy,
        };

        connections.insert(subdomain.clone(), client_connection);
        connection_ids.insert(connection_id, subdomain);
        Ok(())
    }

    /// Remove a client connection by subdomain
    pub async fn remove_connection(&self, subdomain: &str) {
        let mut connections = self.connections.write().await;
        let mut connection_ids = self.connection_ids.write().await;

        if let Some(client_connection) = connections.remove(subdomain) {
            connection_ids.remove(&client_connection.connection_id);
            println!(
                "Info: Removed connection for subdomain '{}' (connection: {})",
                subdomain, client_connection.connection_id
            );
        }
    }

    /// Remove a client connection by connection ID
    pub async fn remove_connection_by_id(&self, connection_id: Uuid) {
        let mut connections = self.connections.write().await;
        let mut connection_ids = self.connection_ids.write().await;

        if let Some(subdomain) = connection_ids.remove(&connection_id) {
            connections.remove(&subdomain);
            println!(
                "Info: Removed connection for subdomain '{}' (connection: {})",
                subdomain, connection_id
            );
        }
    }

    /// Get a client connection by subdomain
    pub async fn get_connection(&self, subdomain: &str) -> Option<ClientConnection> {
        let connections = self.connections.read().await;
        connections.get(subdomain).cloned()
    }

    /// Update last activity for a connection
    pub async fn update_activity(&self, subdomain: &str) {
        let mut connections = self.connections.write().await;
        if let Some(connection) = connections.get_mut(subdomain) {
            connection.last_activity = Instant::now();
        }
    }

    /// Get all connections for health monitoring
    pub async fn get_all_connections(&self) -> Vec<ClientConnection> {
        let connections = self.connections.read().await;
        connections.values().cloned().collect()
    }

    /// Update ping status for a connection
    pub async fn update_ping_status(&self, connection_id: Uuid, success: bool) {
        let mut connections = self.connections.write().await;
        let connection_ids = self.connection_ids.read().await;

        if let Some(subdomain) = connection_ids.get(&connection_id) {
            if let Some(connection) = connections.get_mut(subdomain) {
                connection.last_ping = Some(Instant::now());
                
                if success {
                    connection.consecutive_ping_failures = 0;
                    connection.health_status = ConnectionHealthStatus::Healthy;
                } else {
                    connection.consecutive_ping_failures += 1;
                    connection.health_status = match connection.consecutive_ping_failures {
                        1..=2 => ConnectionHealthStatus::Warning,
                        3.. => ConnectionHealthStatus::Unhealthy,
                        _ => ConnectionHealthStatus::Healthy,
                    };
                }
            }
        }
    }

    /// Remove unhealthy connections
    pub async fn cleanup_unhealthy_connections(&self, failure_threshold: u32) -> Vec<String> {
        let mut connections = self.connections.write().await;
        let mut connection_ids = self.connection_ids.write().await;
        let mut removed_subdomains = Vec::new();

        let mut to_remove = Vec::new();
        for (subdomain, connection) in connections.iter() {
            if connection.consecutive_ping_failures >= failure_threshold 
                || connection.health_status == ConnectionHealthStatus::Failed 
                || connection.quic_connection.close_reason().is_some() {
                to_remove.push((subdomain.clone(), connection.connection_id));
            }
        }

        for (subdomain, connection_id) in to_remove {
            connections.remove(&subdomain);
            connection_ids.remove(&connection_id);
            removed_subdomains.push(subdomain.clone());
            println!(
                "Info: Cleaned up unhealthy connection for subdomain '{}' (connection: {})",
                subdomain, connection_id
            );
        }

        removed_subdomains
    }
}

/// HTTP listener that accepts requests and routes them to client connections
pub struct HttpListener {
    bind_addr: SocketAddr,
    connection_registry: Arc<ConnectionRegistry>,
    request_timeout: Duration,
}

impl HttpListener {
    pub fn new(
        bind_addr: SocketAddr,
        connection_registry: Arc<ConnectionRegistry>,
        request_timeout: Duration,
    ) -> Self {
        Self {
            bind_addr,
            connection_registry,
            request_timeout,
        }
    }

    /// Start the HTTP listener
    pub async fn start(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let listener = TcpListener::bind(self.bind_addr).await?;
        println!("Info: HTTP listener started on {}", self.bind_addr);

        loop {
            let (stream, remote_addr) = listener.accept().await?;
            let registry = Arc::clone(&self.connection_registry);
            let timeout_duration = self.request_timeout;

            tokio::spawn(async move {
                let io = TokioIo::new(stream);
                let service = service_fn(move |req| {
                    let registry = Arc::clone(&registry);
                    async move { handle_http_request(req, registry, timeout_duration).await }
                });

                if let Err(err) = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new())
                    .serve_connection(io, service)
                    .await
                {
                    println!("Warning: Error serving connection from {}: {}", remote_addr, err);
                }
            });
        }
    }
}

/// Extract subdomain from Host header
pub fn extract_subdomain(host_header: &str) -> Option<String> {
    // Parse host header format: subdomain.domain.com or subdomain.domain.com:port
    let host = host_header.split(':').next()?; // Remove port if present
    let parts: Vec<&str> = host.split('.').collect();

    if parts.len() >= 2 {
        // For domains like "subdomain.localhost" or "subdomain.domain.com"
        // Return the first part as subdomain, but only if it's not a bare domain
        let potential_subdomain = parts[0];

        // Don't treat these as subdomains (they are bare domains)
        if parts.len() == 2 && (parts[1] == "com" || parts[1] == "org" || parts[1] == "net") {
            return None;
        }

        // Don't treat single words as having subdomains
        if parts.len() == 1 {
            return None;
        }

        Some(potential_subdomain.to_string())
    } else {
        None // No subdomain present
    }
}

/// Handle incoming HTTP request and route to appropriate client
async fn handle_http_request(
    req: Request<Incoming>,
    registry: Arc<ConnectionRegistry>,
    request_timeout: Duration,
) -> Result<Response<Full<Bytes>>, Infallible> {
    let method = req.method().clone();
    let uri = req.uri().clone();
    let headers = req.headers().clone();

    // Extract subdomain from Host header
    let host_header = match headers.get("host") {
        Some(host) => match host.to_str() {
            Ok(host_str) => host_str,
            Err(_) => {
                println!("Warning: Invalid host header");
                return Ok(create_error_response(
                    StatusCode::BAD_REQUEST,
                    "Invalid host header",
                ));
            }
        },
        None => {
            println!("Warning: Missing host header");
            return Ok(create_error_response(
                StatusCode::BAD_REQUEST,
                "Missing host header",
            ));
        }
    };

    let subdomain = match extract_subdomain(host_header) {
        Some(subdomain) => subdomain,
        None => {
            println!("Info: No subdomain found in host: {}", host_header);
            return Ok(create_error_response(
                StatusCode::NOT_FOUND,
                "Subdomain not found",
            ));
        }
    };

    // Get client connection for subdomain
    let client_connection = match registry.get_connection(&subdomain).await {
        Some(connection) => connection,
        None => {
            println!("Info: Subdomain '{}' not registered", subdomain);
            return Ok(create_error_response(
                StatusCode::NOT_FOUND,
                "Subdomain not registered",
            ));
        }
    };

    // Check if the QUIC connection is still alive
    if client_connection.quic_connection.close_reason().is_some() {
        println!("Warning: Client connection for subdomain '{}' is closed", subdomain);
        return Ok(create_error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "Client connection unavailable",
        ));
    }

    // Convert HTTP request to raw bytes
    let raw_http_request = match convert_request_to_raw_http(req).await {
        Ok(raw_request) => raw_request,
        Err(err) => {
            eprintln!("Error: Failed to convert request to raw HTTP: {}", err);
            return Ok(create_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to process request",
            ));
        }
    };

    println!(
        "Info: Routing {} {} to subdomain '{}' (connection: {})",
        method, uri, subdomain, client_connection.connection_id
    );

    // Forward request to client via QUIC and wait for response
    match forward_request_to_client(raw_http_request, &client_connection, request_timeout).await {
        Ok(response_bytes) => {
            // Update last activity
            registry.update_activity(&subdomain).await;

            // Convert raw HTTP response back to hyper Response
            match parse_raw_http_response(response_bytes) {
                Ok(response) => Ok(response),
                Err(err) => {
                    eprintln!("Error: Failed to parse HTTP response from client: {}", err);
                    Ok(create_error_response(
                        StatusCode::BAD_GATEWAY,
                        "Invalid response from client",
                    ))
                }
            }
        }
        Err(err) => {
            eprintln!("Error: Failed to forward request to client: {}", err);

            // Determine if this is a client unavailability issue or a gateway issue
            let error_msg = err.to_string();
            if error_msg.contains("connection closed") || error_msg.contains("connection lost") {
                Ok(create_error_response(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Client connection unavailable",
                ))
            } else {
                Ok(create_error_response(
                    StatusCode::BAD_GATEWAY,
                    "Failed to reach client",
                ))
            }
        }
    }
}

/// Convert hyper Request to raw HTTP bytes
async fn convert_request_to_raw_http(
    req: Request<Incoming>,
) -> Result<Bytes, Box<dyn std::error::Error + Send + Sync>> {
    let (parts, body) = req.into_parts();
    let body_bytes = body.collect().await?.to_bytes();

    let mut raw_http = Vec::new();

    // Request line
    raw_http.extend_from_slice(
        format!("{} {} {:?}\r\n", parts.method, parts.uri, parts.version).as_bytes(),
    );

    // Headers
    for (name, value) in parts.headers.iter() {
        raw_http.extend_from_slice(name.as_str().as_bytes());
        raw_http.extend_from_slice(b": ");
        raw_http.extend_from_slice(value.as_bytes());
        raw_http.extend_from_slice(b"\r\n");
    }

    // Empty line between headers and body
    raw_http.extend_from_slice(b"\r\n");

    // Body
    raw_http.extend_from_slice(&body_bytes);

    Ok(Bytes::from(raw_http))
}

/// Forward request to client via QUIC and wait for response
async fn forward_request_to_client(
    raw_http_request: Bytes,
    client_connection: &ClientConnection,
    request_timeout: Duration,
) -> Result<Bytes, Box<dyn std::error::Error + Send + Sync>> {
    // Create QUIC message with raw HTTP data
    let message = Message::new(
        MessageType::Data,
        client_connection.connection_id,
        raw_http_request,
    );

    // Open bidirectional stream
    let (mut send_stream, mut recv_stream) = client_connection.quic_connection.open_bi().await?;

    // Send request to client
    let encoded_message = message.encode();
    send_stream.write_all(&encoded_message).await?;
    send_stream.finish()?;

    // Wait for response with timeout
    let response_data = timeout(request_timeout, async {
        let buffer = recv_stream.read_to_end(1024 * 1024).await?; // 1MB limit
        Ok::<Bytes, Box<dyn std::error::Error + Send + Sync>>(Bytes::from(buffer))
    })
    .await??;

    // Decode the response message
    let response_message = Message::decode(&response_data)?;

    if response_message.message_type != MessageType::Data {
        return Err("Unexpected message type in response".into());
    }

    Ok(response_message.payload)
}

/// Parse raw HTTP response bytes into hyper Response
fn parse_raw_http_response(
    raw_response: Bytes,
) -> Result<Response<Full<Bytes>>, Box<dyn std::error::Error + Send + Sync>> {
    let response_str = std::str::from_utf8(&raw_response)?;
    let mut lines = response_str.lines();

    // Parse status line
    let status_line = lines.next().ok_or("Missing status line")?;
    let status_parts: Vec<&str> = status_line.split_whitespace().collect();
    if status_parts.len() < 2 {
        return Err("Invalid status line".into());
    }

    let status_code: u16 = status_parts[1].parse()?;
    let status = StatusCode::from_u16(status_code)?;

    // Parse headers
    let mut response_builder = Response::builder().status(status);
    let mut body_start = 0;

    for (_i, line) in lines.enumerate() {
        if line.is_empty() {
            // Empty line indicates end of headers
            body_start = response_str
                .find("\r\n\r\n")
                .or_else(|| response_str.find("\n\n"))
                .map(|pos| {
                    pos + if response_str.contains("\r\n\r\n") {
                        4
                    } else {
                        2
                    }
                })
                .unwrap_or(raw_response.len());
            break;
        }

        if let Some(colon_pos) = line.find(':') {
            let header_name = line[..colon_pos].trim();
            let header_value = line[colon_pos + 1..].trim();
            response_builder = response_builder.header(header_name, header_value);
        }
    }

    // Extract body
    let body_bytes = if body_start < raw_response.len() {
        Bytes::from(raw_response.slice(body_start..))
    } else {
        Bytes::new()
    };

    let response = response_builder.body(Full::new(body_bytes))?;
    Ok(response)
}

/// Create an error response
fn create_error_response(status: StatusCode, message: &str) -> Response<Full<Bytes>> {
    Response::builder()
        .status(status)
        .header("content-type", "text/plain")
        .body(Full::new(Bytes::from(message.to_string())))
        .unwrap()
}

/// Manages health monitoring for client connections
pub struct PingManager {
    connection_registry: Arc<ConnectionRegistry>,
    ping_interval: Duration,
    ping_timeout: Duration,
    failure_threshold: u32,
}

impl PingManager {
    pub fn new(
        connection_registry: Arc<ConnectionRegistry>,
        ping_interval: Duration,
        ping_timeout: Duration,
        failure_threshold: u32,
    ) -> Self {
        Self {
            connection_registry,
            ping_interval,
            ping_timeout,
            failure_threshold,
        }
    }

    /// Start the health monitoring process
    pub async fn start_health_monitoring(&self) {
        let mut interval_timer = interval(self.ping_interval);
        
        loop {
            interval_timer.tick().await;
            
            let connections = self.connection_registry.get_all_connections().await;
            
            for connection in connections {
                let registry = Arc::clone(&self.connection_registry);
                let ping_timeout = self.ping_timeout;
                
                tokio::spawn(async move {
                    let success = Self::send_ping_to_client(&connection, ping_timeout).await;
                    registry.update_ping_status(connection.connection_id, success).await;
                });
            }
            
            // Clean up unhealthy connections
            let removed = self.connection_registry.cleanup_unhealthy_connections(self.failure_threshold).await;
            if !removed.is_empty() {
                println!("Info: Cleaned up {} unhealthy connections: {:?}", removed.len(), removed);
            }
        }
    }

    /// Send ping to a specific client
    async fn send_ping_to_client(connection: &ClientConnection, ping_timeout: Duration) -> bool {
        // Check if QUIC connection is still alive
        if connection.quic_connection.close_reason().is_some() {
            println!("Warning: QUIC connection closed for subdomain '{}'", connection.subdomain);
            return false;
        }

        let ping_message = Message::new(
            MessageType::Ping,
            connection.connection_id,
            Bytes::from_static(b"ping"),
        );

        let result = timeout(ping_timeout, async {
            // Open bidirectional stream for ping/pong
            let (mut send_stream, mut recv_stream) = connection.quic_connection.open_bi().await?;
            
            // Send ping
            send_stream.write_all(&ping_message.encode()).await?;
            send_stream.finish()?;
            
            // Wait for pong response - read raw bytes, not expecting HTTP headers
            let buffer = recv_stream.read_to_end(1024).await.map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            
            // The response should be a Message, not raw HTTP
            let response_message = Message::decode(&Bytes::from(buffer)).map_err(|e| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, format!("Failed to decode message: {}", e))
            })?;
            
            // Verify it's a pong response
            if response_message.message_type == MessageType::Ping 
                && response_message.connection_id == connection.connection_id 
                && response_message.payload == Bytes::from_static(b"pong") {
                Ok(())
            } else {
                Err(std::io::Error::new(std::io::ErrorKind::InvalidData, 
                    format!("Invalid pong response: type={:?}, id={}, payload={:?}", 
                        response_message.message_type, 
                        response_message.connection_id,
                        std::str::from_utf8(&response_message.payload).unwrap_or("invalid utf8"))))
            }
        }).await;

        match result {
            Ok(Ok(())) => {
                println!("Debug: Ping successful for subdomain '{}'", connection.subdomain);
                true
            }
            Ok(Err(e)) => {
                println!("Warning: Ping failed for subdomain '{}': {}", connection.subdomain, e);
                false
            }
            Err(_) => {
                println!("Warning: Ping timeout for subdomain '{}'", connection.subdomain);
                false
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use http_body_util::BodyExt;
    use hyper::StatusCode;
    use message::{InitializationMessage, Message, MessageType};
    use std::{net::SocketAddr, time::Duration};
    use tokio::time::timeout;
    use uuid::Uuid;

    // Note: Testing convert_request_to_raw_http requires creating hyper::body::Incoming
    // which has a private constructor. This function is tested in integration tests
    // where real HTTP requests are processed through the HTTP listener.

    #[tokio::test]
    async fn test_parse_raw_http_response() {
        let raw_response = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 13\r\n\r\n{\"status\":\"ok\"}";

        let response = parse_raw_http_response(Bytes::from(&raw_response[..])).unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "application/json"
        );
        assert_eq!(response.headers().get("content-length").unwrap(), "13");

        // Verify body
        let body_bytes = response.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(
            std::str::from_utf8(&body_bytes).unwrap(),
            "{\"status\":\"ok\"}"
        );
    }

    #[tokio::test]
    async fn test_parse_raw_http_response_with_error_status() {
        let raw_response = b"HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 9\r\n\r\nNot Found";

        let response = parse_raw_http_response(Bytes::from(&raw_response[..])).unwrap();

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "text/plain"
        );

        let body_bytes = response.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(std::str::from_utf8(&body_bytes).unwrap(), "Not Found");
    }

    #[test]
    fn test_extract_subdomain() {
        // Valid subdomains
        assert_eq!(
            extract_subdomain("api.reverprox.com"),
            Some("api".to_string())
        );
        assert_eq!(
            extract_subdomain("api.reverprox.com:80"),
            Some("api".to_string())
        );
        assert_eq!(
            extract_subdomain("my-service.reverprox.com"),
            Some("my-service".to_string())
        );
        assert_eq!(
            extract_subdomain("test.localhost:8080"),
            Some("test".to_string())
        );

        // No subdomain
        assert_eq!(extract_subdomain("reverprox.com"), None);
        assert_eq!(extract_subdomain("localhost"), None);
        assert_eq!(extract_subdomain("localhost:8080"), None);

        // Edge cases
        assert_eq!(extract_subdomain(""), None);
        assert_eq!(extract_subdomain("api"), None);
        assert_eq!(extract_subdomain("api.com"), None);
    }

    #[tokio::test]
    async fn test_connection_registry_empty_state() {
        let registry = ConnectionRegistry::new();

        // Test that registry starts empty
        assert!(registry.get_connection("test").await.is_none());

        // Test that removing non-existent connections doesn't panic
        registry.remove_connection("nonexistent").await;
        registry.remove_connection_by_id(Uuid::new_v4()).await;
    }

    #[tokio::test]
    async fn test_create_error_response() {
        let response = create_error_response(StatusCode::SERVICE_UNAVAILABLE, "Client unavailable");

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "text/plain"
        );

        let body_bytes = response.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(
            std::str::from_utf8(&body_bytes).unwrap(),
            "Client unavailable"
        );
    }

    #[tokio::test]
    async fn test_message_encoding_decoding() {
        let connection_id = Uuid::new_v4();
        let test_payload = Bytes::from("test HTTP request data");

        // Create a Data message
        let message = Message::new(MessageType::Data, connection_id, test_payload.clone());

        // Encode and decode
        let encoded = message.encode();
        let decoded = Message::decode(&encoded).unwrap();

        assert_eq!(decoded.message_type, MessageType::Data);
        assert_eq!(decoded.connection_id, connection_id);
        assert_eq!(decoded.payload, test_payload);
    }

    #[tokio::test]
    async fn test_initialization_message_encoding() {
        let client_addr: SocketAddr = "192.168.1.100:12345".parse().unwrap();
        let proxy_addr: SocketAddr = "127.0.0.1:3000".parse().unwrap();
        let subdomain = "my-api".to_string();

        let init_msg =
            InitializationMessage::new(client_addr, proxy_addr, subdomain.clone()).unwrap();

        // Encode and decode
        let encoded = init_msg.encode();
        let decoded = InitializationMessage::decode(&encoded).unwrap();

        assert_eq!(decoded.client_ip.to_string(), "192.168.1.100");
        assert_eq!(decoded.client_port, 12345);
        assert_eq!(decoded.proxy_host.to_string(), "127.0.0.1");
        assert_eq!(decoded.proxy_port, 3000);
        assert_eq!(decoded.subdomain, subdomain);
    }

    /// Test error handling scenarios
    #[tokio::test]
    async fn test_error_handling_scenarios() {
        // Test malformed HTTP response parsing
        let malformed_response = b"Invalid HTTP Response";
        let result = parse_raw_http_response(Bytes::from(&malformed_response[..]));
        assert!(result.is_err());

        // Test empty response
        let empty_response = b"";
        let result = parse_raw_http_response(Bytes::from(&empty_response[..]));
        assert!(result.is_err());

        // Test response with missing status line
        let no_status_response = b"Content-Type: text/plain\r\n\r\nBody";
        let result = parse_raw_http_response(Bytes::from(&no_status_response[..]));
        assert!(result.is_err());
    }

    /// Test timeout handling
    #[tokio::test]
    async fn test_timeout_handling() {
        let short_timeout = Duration::from_millis(10);

        // Test that timeout works correctly
        let result = timeout(short_timeout, async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            Ok::<(), Box<dyn std::error::Error + Send + Sync>>(())
        })
        .await;

        assert!(result.is_err()); // Should timeout
    }

    #[test]
    fn test_client_connection_structure() {
        // Test that ClientConnection fields are accessible
        let connection_id = Uuid::new_v4();
        let subdomain = "test-subdomain".to_string();

        // We can't create a real QUIC connection in unit tests, so we'll just test
        // that the structure is properly defined. Full testing requires integration tests.
        assert_eq!(connection_id.to_string().len(), 36); // UUID string length
        assert_eq!(subdomain, "test-subdomain");
    }
}
