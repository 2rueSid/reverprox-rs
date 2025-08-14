# Server HTTP Interface and Routing Logic

## Overview

The server HTTP interface is responsible for accepting incoming HTTP requests from internet users and routing them to the appropriate client connections via QUIC. This component acts as the public-facing gateway that enables users to access local services through custom subdomains.

## Architecture

The HTTP interface consists of three main components:

1. **HTTP Listener**: Accepts incoming HTTP requests on the public interface
2. **Subdomain Extractor**: Parses the Host header to determine routing destination
3. **Request Router**: Maps subdomains to active client connections and forwards requests

```mermaid
graph TB
    Internet[Internet User] -->|HTTP Request| HTTPListener[HTTP Listener]
    HTTPListener -->|Extract Host| SubdomainExtractor[Subdomain Extractor]
    SubdomainExtractor -->|Route Request| RequestRouter[Request Router]
    RequestRouter -->|QUIC Message::Data| ClientConnection[Client Connection]
    ClientConnection -->|HTTP Response| RequestRouter
    RequestRouter -->|HTTP Response| Internet

    subgraph "Connection Registry"
        ConnectionMap[Subdomain -> Connection Map]
    end

    RequestRouter --> ConnectionMap
```

## HTTP Listener Implementation

### Binding and Configuration

The HTTP listener binds to the configured public interface (typically port 80 for HTTP and 443 for HTTPS):

```rust
pub struct HttpListener {
    bind_addr: SocketAddr,
    connection_registry: Arc<ConnectionRegistry>,
}

impl HttpListener {
    pub async fn start(&self) -> Result<(), Box<dyn Error>> {
        let listener = TcpListener::bind(self.bind_addr).await?;

        loop {
            let (stream, _) = listener.accept().await?;
            let registry = Arc::clone(&self.connection_registry);

            tokio::spawn(async move {
                if let Err(e) = handle_connection(stream, registry).await {
                    eprintln!("Error handling connection: {}", e);
                }
            });
        }
    }
}
```

### Request Processing Flow

1. **Accept Connection**: Accept incoming TCP connection
2. **Parse HTTP Request**: Read and parse the HTTP request headers and body
3. **Extract Host Header**: Parse the Host header to determine the target subdomain
4. **Route Request**: Look up the client connection associated with the subdomain
5. **Forward via QUIC**: Send the raw HTTP request to the client via QUIC Data message
6. **Handle Response**: Receive the HTTP response from the client and forward to the original requester

## Subdomain Extraction

### Host Header Parsing

The subdomain extraction logic parses the Host header to determine the routing destination:

```rust
pub fn extract_subdomain(host_header: &str) -> Option<String> {
    // Parse host header format: subdomain.domain.com or subdomain.domain.com:port
    let host = host_header.split(':').next()?; // Remove port if present
    let parts: Vec<&str> = host.split('.').collect();

    if parts.len() >= 3 {
        Some(parts[0].to_string()) // Return the subdomain part
    } else {
        None // No subdomain present
    }
}
```

### Supported Host Header Formats

- `api.reverprox.com` → subdomain: `api`
- `api.reverprox.com:80` → subdomain: `api`
- `my-service.reverprox.com` → subdomain: `my-service`
- `reverprox.com` → no subdomain (returns None)

## Request Routing Logic

### Connection Registry

The connection registry maintains a mapping between subdomains and active client connections:

```rust
pub struct ConnectionRegistry {
    connections: RwLock<HashMap<String, ClientConnection>>,
}

pub struct ClientConnection {
    pub connection_id: Uuid,
    pub subdomain: String,
    pub quic_connection: Connection,
    pub last_activity: Instant,
}
```

### Routing Algorithm

1. **Subdomain Lookup**: Check if the extracted subdomain exists in the connection registry
2. **Connection Validation**: Verify the client connection is still active
3. **Request Forwarding**: Convert HTTP request to QUIC Data message and send to client
4. **Response Handling**: Wait for response from client and forward back to original requester

```rust
pub async fn route_request(
    subdomain: &str,
    http_request: Bytes,
    registry: &ConnectionRegistry,
) -> Result<Bytes, RoutingError> {
    let connection = registry.get_connection(subdomain)
        .ok_or(RoutingError::SubdomainNotFound)?;

    // Create QUIC message with raw HTTP data
    let message = Message::new(
        MessageType::Data,
        connection.connection_id,
        http_request,
    );

    // Send to client via QUIC
    connection.send_message(message).await?;

    // Wait for response from client
    let response = connection.receive_response().await?;

    Ok(response.payload)
}
```

## Error Handling

### HTTP Status Codes

The server returns appropriate HTTP status codes for different error scenarios:

- **404 Not Found**: Subdomain not registered or no active client connection
- **502 Bad Gateway**: Client connection failed or client returned error
- **503 Service Unavailable**: Server overloaded or client temporarily unavailable
- **504 Gateway Timeout**: Client did not respond within timeout period

### Error Response Format

```rust
pub enum RoutingError {
    SubdomainNotFound,
    ClientUnavailable,
    ClientTimeout,
    ConnectionFailed,
}

impl RoutingError {
    pub fn to_http_response(&self) -> (u16, &'static str, &'static str) {
        match self {
            RoutingError::SubdomainNotFound => (404, "Not Found", "Subdomain not registered"),
            RoutingError::ClientUnavailable => (503, "Service Unavailable", "Client temporarily unavailable"),
            RoutingError::ClientTimeout => (504, "Gateway Timeout", "Client did not respond"),
            RoutingError::ConnectionFailed => (502, "Bad Gateway", "Connection to client failed"),
        }
    }
}
```

## Raw HTTP Forwarding

### Request Preservation

The server forwards complete raw HTTP requests to maintain full compatibility:

- **Headers**: All HTTP headers are preserved and forwarded
- **Method**: HTTP method (GET, POST, PUT, DELETE, etc.) is maintained
- **Body**: Request body is forwarded without modification
- **Query Parameters**: URL query parameters are preserved

### Response Handling

HTTP responses from clients are forwarded back to the original requester without modification:

- **Status Code**: Original HTTP status code is preserved
- **Headers**: All response headers are forwarded
- **Body**: Response body is not modified or inspected

## Performance Considerations

### Connection Pooling

The HTTP listener uses connection pooling to handle multiple concurrent requests efficiently:

- **Async Processing**: Each HTTP request is handled in a separate async task
- **Connection Reuse**: TCP connections are reused when possible
- **Resource Limits**: Configurable limits on concurrent connections and request size

### Memory Management

- **Streaming**: Large HTTP payloads are streamed rather than loaded entirely into memory
- **Buffer Limits**: Configurable limits on request/response buffer sizes
- **Connection Cleanup**: Inactive connections are cleaned up automatically

## Security Considerations

### Input Validation

- **Host Header Validation**: Host headers are validated to prevent header injection attacks
- **Subdomain Validation**: Subdomains are validated against allowed character sets
- **Request Size Limits**: Maximum request size limits prevent memory exhaustion

### Access Control

- **Subdomain Isolation**: Each subdomain is isolated to its registered client
- **Connection Validation**: Client connections are validated before forwarding requests
- **Rate Limiting**: Optional rate limiting can be implemented per subdomain

## Configuration

### Environment Variables

- `REVERPROX_HTTP_BIND_ADDR`: HTTP listener bind address (default: "0.0.0.0:80")
- `REVERPROX_HTTPS_BIND_ADDR`: HTTPS listener bind address (default: "0.0.0.0:443")
- `REVERPROX_MAX_REQUEST_SIZE`: Maximum HTTP request size in bytes (default: 10MB)
- `REVERPROX_REQUEST_TIMEOUT`: Request timeout in seconds (default: 30)

### Local Testing Configuration

For local development and testing:

- `REVERPROX_HTTP_BIND_ADDR=127.0.0.1:8080`: Bind to localhost only
- `REVERPROX_DOMAIN=localhost`: Use localhost as base domain
- Host header format: `subdomain.localhost:8080`

## Integration with QUIC Layer

### Message Flow

1. **HTTP → QUIC**: Raw HTTP requests are wrapped in QUIC Data messages
2. **Connection Mapping**: QUIC connection IDs are mapped to subdomains
3. **Bidirectional Communication**: HTTP responses flow back through the same QUIC connection
4. **Error Propagation**: QUIC connection errors are translated to HTTP error responses

### Protocol Compatibility

The HTTP interface is designed to work seamlessly with the existing QUIC message protocol:

- **MessageType::Data**: Used for HTTP request/response transport
- **Connection ID**: Maps HTTP requests to specific client connections
- **Raw Payload**: HTTP data is transported without modification in message payload
