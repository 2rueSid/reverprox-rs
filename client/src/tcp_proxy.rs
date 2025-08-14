use anyhow::Result;
use bytes::Bytes;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

/// Errors that can occur during TCP proxy operations
#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    #[error("Connection refused: local service not available")]
    ConnectionRefused,

    #[error("Connection timeout: local service did not respond in time")]
    Timeout,

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),


}

/// Configuration for TCP proxy timeouts
pub struct ProxyConfig {
    pub connection_timeout: Duration,
    pub read_timeout: Duration,
    pub write_timeout: Duration,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            connection_timeout: Duration::from_secs(5),
            read_timeout: Duration::from_secs(30),
            write_timeout: Duration::from_secs(10),
        }
    }
}

/// Forward raw HTTP request to local service and return raw HTTP response
pub async fn forward_http_request(
    request_data: Bytes,
    local_addr: SocketAddr,
) -> Result<Bytes, ProxyError> {
    forward_http_request_with_config(request_data, local_addr, &ProxyConfig::default()).await
}

/// Forward raw HTTP request to local service with custom configuration
pub async fn forward_http_request_with_config(
    request_data: Bytes,
    local_addr: SocketAddr,
    config: &ProxyConfig,
) -> Result<Bytes, ProxyError> {
    // Establish TCP connection to local service
    let mut stream = match timeout(config.connection_timeout, TcpStream::connect(local_addr)).await
    {
        Ok(Ok(stream)) => stream,
        Ok(Err(e)) => {
            return match e.kind() {
                std::io::ErrorKind::ConnectionRefused => Err(ProxyError::ConnectionRefused),
                _ => Err(ProxyError::Io(e)),
            };
        }
        Err(_) => return Err(ProxyError::Timeout),
    };

    // Send HTTP request to local service
    if let Err(_) = timeout(config.write_timeout, stream.write_all(&request_data)).await {
        return Err(ProxyError::Timeout);
    }

    // Flush to ensure data is sent
    if let Err(_) = timeout(config.write_timeout, stream.flush()).await {
        return Err(ProxyError::Timeout);
    }

    // Read HTTP response from local service
    let mut response_buffer = Vec::new();

    // Read response with timeout
    match timeout(
        config.read_timeout,
        read_full_response(&mut stream, &mut response_buffer),
    )
    .await
    {
        Ok(Ok(_)) => {
            if response_buffer.is_empty() {
                // No response received, return 502
                Ok(create_error_response(502, "Service Unavailable"))
            } else {
                Ok(Bytes::from(response_buffer))
            }
        }
        Ok(Err(e)) => {
            // IO error during read
            if response_buffer.is_empty() {
                Err(ProxyError::Io(e))
            } else {
                // Return partial response if we got some data
                Ok(Bytes::from(response_buffer))
            }
        }
        Err(_) => {
            // Timeout during read
            if response_buffer.is_empty() {
                Err(ProxyError::Timeout)
            } else {
                // Return partial response if we got some data before timeout
                Ok(Bytes::from(response_buffer))
            }
        }
    }
}

/// Read the complete HTTP response from the stream
async fn read_full_response(
    stream: &mut TcpStream,
    buffer: &mut Vec<u8>,
) -> Result<(), std::io::Error> {
    let mut temp_buffer = [0u8; 4096];

    loop {
        match stream.read(&mut temp_buffer).await {
            Ok(0) => {
                // Connection closed by remote, this is normal for HTTP/1.1
                break;
            }
            Ok(n) => {
                buffer.extend_from_slice(&temp_buffer[..n]);
            }
            Err(e) => {
                // Check if it's a "would block" error, which is normal for non-blocking I/O
                if e.kind() == std::io::ErrorKind::WouldBlock {
                    continue;
                }
                return Err(e);
            }
        }
    }

    Ok(())
}

/// Create a properly formatted HTTP error response
pub fn create_error_response(status_code: u16, message: &str) -> Bytes {
    let status_text = match status_code {
        502 => "Bad Gateway",
        504 => "Gateway Timeout",
        _ => "Internal Server Error",
    };

    let body = format!("{}\r\n", message);
    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status_code,
        status_text,
        body.len(),
        body
    );

    Bytes::from(response.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Create a mock HTTP server for testing
    async fn create_mock_server(response: &'static str) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                // Read the request (we don't need to parse it for testing)
                let mut buffer = [0u8; 1024];
                let _ = stream.read(&mut buffer).await;

                // Send the mock response
                let _ = stream.write_all(response.as_bytes()).await;
                let _ = stream.flush().await;
            }
        });

        // Give the server a moment to start
        tokio::time::sleep(Duration::from_millis(10)).await;
        addr
    }

    /// Create a mock server that refuses connections
    async fn create_unavailable_server() -> SocketAddr {
        // Bind to a port and then immediately drop the listener
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        addr
    }

    /// Create a mock server that accepts connections but never responds
    async fn create_slow_server() -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            if let Ok((mut _stream, _)) = listener.accept().await {
                // Accept connection but never send response
                tokio::time::sleep(Duration::from_secs(60)).await;
            }
        });

        tokio::time::sleep(Duration::from_millis(10)).await;
        addr
    }

    #[tokio::test]
    async fn test_successful_http_forwarding() {
        let mock_response = "HTTP/1.1 200 OK\r\nContent-Length: 13\r\n\r\nHello, World!";
        let server_addr = create_mock_server(mock_response).await;

        let request = Bytes::from("GET / HTTP/1.1\r\nHost: localhost\r\n\r\n");

        let result = forward_http_request(request, server_addr).await;
        assert!(result.is_ok());

        let response = result.unwrap();
        let response_str = String::from_utf8(response.to_vec()).unwrap();
        assert!(response_str.contains("200 OK"));
        assert!(response_str.contains("Hello, World!"));
    }

    #[tokio::test]
    async fn test_connection_refused() {
        let server_addr = create_unavailable_server().await;
        let request = Bytes::from("GET / HTTP/1.1\r\nHost: localhost\r\n\r\n");

        let result = forward_http_request(request, server_addr).await;
        assert!(result.is_err());

        match result.unwrap_err() {
            ProxyError::ConnectionRefused => {} // Expected
            e => panic!("Expected ConnectionRefused, got: {:?}", e),
        }
    }

    #[tokio::test]
    async fn test_connection_timeout() {
        let server_addr = create_slow_server().await;
        let request = Bytes::from("GET / HTTP/1.1\r\nHost: localhost\r\n\r\n");

        let config = ProxyConfig {
            connection_timeout: Duration::from_millis(100),
            read_timeout: Duration::from_millis(100),
            write_timeout: Duration::from_millis(100),
        };

        let result = forward_http_request_with_config(request, server_addr, &config).await;
        assert!(result.is_err());

        match result.unwrap_err() {
            ProxyError::Timeout => {} // Expected
            e => panic!("Expected Timeout, got: {:?}", e),
        }
    }

    #[tokio::test]
    async fn test_create_error_response_502() {
        let response = create_error_response(502, "Service Unavailable");
        let response_str = String::from_utf8(response.to_vec()).unwrap();

        assert!(response_str.contains("HTTP/1.1 502 Bad Gateway"));
        assert!(response_str.contains("Content-Type: text/plain"));
        assert!(response_str.contains("Service Unavailable"));
        assert!(response_str.contains("Connection: close"));
    }

    #[tokio::test]
    async fn test_create_error_response_504() {
        let response = create_error_response(504, "Request Timeout");
        let response_str = String::from_utf8(response.to_vec()).unwrap();

        assert!(response_str.contains("HTTP/1.1 504 Gateway Timeout"));
        assert!(response_str.contains("Request Timeout"));
    }

    #[tokio::test]
    async fn test_post_request_with_body() {
        let mock_response = "HTTP/1.1 201 Created\r\nContent-Length: 7\r\n\r\nCreated";
        let server_addr = create_mock_server(mock_response).await;

        let request_body = r#"{"name": "test"}"#;
        let request = format!(
            "POST /api/users HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            request_body.len(),
            request_body
        );

        let result = forward_http_request(Bytes::from(request), server_addr).await;
        assert!(result.is_ok());

        let response = result.unwrap();
        let response_str = String::from_utf8(response.to_vec()).unwrap();
        assert!(response_str.contains("201 Created"));
    }

    #[tokio::test]
    async fn test_large_response() {
        // Create a large response to test buffer handling
        let large_body = "x".repeat(10000);
        let mock_response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
            large_body.len(),
            large_body
        );
        let server_addr = create_mock_server(Box::leak(mock_response.into_boxed_str())).await;

        let request = Bytes::from("GET /large HTTP/1.1\r\nHost: localhost\r\n\r\n");

        let result = forward_http_request(request, server_addr).await;
        assert!(result.is_ok());

        let response = result.unwrap();
        assert!(response.len() > 10000);

        let response_str = String::from_utf8(response.to_vec()).unwrap();
        assert!(response_str.contains("200 OK"));
        assert!(response_str.contains(&large_body));
    }
}
