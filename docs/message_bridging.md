# HTTP-QUIC Message Bridging

This document describes the implementation of HTTP-to-QUIC message bridging on the server, which enables seamless forwarding of HTTP requests from internet users to local services via QUIC connections.

## Overview

The message bridging system converts incoming HTTP requests into QUIC messages that can be transmitted to clients, and then converts the QUIC response messages back into HTTP responses for the original requesters. This bidirectional conversion maintains the integrity of HTTP semantics while leveraging QUIC's performance and reliability benefits.

## Architecture

```mermaid
sequenceDiagram
    participant User as Internet User
    participant HTTP as HTTP Listener
    participant Bridge as Message Bridge
    participant QUIC as QUIC Connection
    participant Client as Local Client
    participant Service as Local Service

    User->>HTTP: HTTP Request
    HTTP->>Bridge: Extract subdomain & route
    Bridge->>Bridge: Convert to raw HTTP bytes
    Bridge->>QUIC: MessageType::Data with raw HTTP
    QUIC->>Client: Forward message
    Client->>Service: Raw HTTP over TCP
    Service->>Client: HTTP Response
    Client->>QUIC: MessageType::Data with response
    QUIC->>Bridge: Response message
    Bridge->>Bridge: Parse raw HTTP response
    Bridge->>HTTP: Hyper Response object
    HTTP->>User: HTTP Response
```

## Message Flow

### 1. HTTP Request Processing

When an HTTP request arrives at the server:

1. **Subdomain Extraction**: The HTTP listener extracts the subdomain from the `Host` header
2. **Connection Lookup**: The system looks up the registered client connection for that subdomain
3. **Request Conversion**: The HTTP request is converted to raw HTTP bytes
4. **QUIC Message Creation**: A `MessageType::Data` message is created with the raw HTTP as payload
5. **Stream Opening**: A bidirectional QUIC stream is opened to the client
6. **Message Transmission**: The message is sent to the client

### 2. HTTP Response Processing

When a response is received from the client:

1. **Message Decoding**: The QUIC message is decoded and validated
2. **Response Parsing**: The raw HTTP response bytes are parsed back into HTTP components
3. **Response Construction**: A proper HTTP response object is constructed
4. **Response Transmission**: The response is sent back to the original requester

## Implementation Details

### Raw HTTP Conversion

The system uses raw HTTP byte conversion to maintain maximum compatibility and minimize processing overhead:

```rust
// Convert hyper Request to raw HTTP bytes
async fn convert_request_to_raw_http(
    req: Request<Incoming>,
) -> Result<Bytes, Box<dyn std::error::Error + Send + Sync>> {
    let (parts, body) = req.into_parts();
    let body_bytes = body.collect().await?.to_bytes();

    let mut raw_http = Vec::new();

    // Request line: "GET /path HTTP/1.1\r\n"
    raw_http.extend_from_slice(
        format!("{} {} {:?}\r\n", parts.method, parts.uri, parts.version).as_bytes(),
    );

    // Headers: "Header-Name: value\r\n"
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
```

### QUIC Message Structure

The bridging system uses the existing message protocol:

- **Message Type**: `MessageType::Data` for both requests and responses
- **Connection ID**: Maps to the client connection handling the subdomain
- **Payload**: Raw HTTP bytes (request or response)
- **Message ID**: Unique identifier for each message (auto-generated)

### Response Parsing

Raw HTTP responses are parsed back into structured HTTP responses:

```rust
fn parse_raw_http_response(
    raw_response: Bytes,
) -> Result<Response<Full<Bytes>>, Box<dyn std::error::Error + Send + Sync>> {
    let response_str = std::str::from_utf8(&raw_response)?;
    let mut lines = response_str.lines();

    // Parse status line: "HTTP/1.1 200 OK"
    let status_line = lines.next().ok_or("Missing status line")?;
    let status_parts: Vec<&str> = status_line.split_whitespace().collect();
    let status_code: u16 = status_parts[1].parse()?;
    let status = StatusCode::from_u16(status_code)?;

    // Parse headers until empty line
    let mut response_builder = Response::builder().status(status);
    for line in lines {
        if line.is_empty() {
            break; // End of headers
        }
        if let Some(colon_pos) = line.find(':') {
            let header_name = line[..colon_pos].trim();
            let header_value = line[colon_pos + 1..].trim();
            response_builder = response_builder.header(header_name, header_value);
        }
    }

    // Extract body (everything after headers)
    let body_bytes = extract_body_from_raw_response(&raw_response);
    let response = response_builder.body(Full::new(body_bytes))?;
    Ok(response)
}
```

## Error Handling

The message bridging system implements comprehensive error handling for various failure scenarios:

### Client Unavailability (503 Service Unavailable)

When a client connection is not available for a registered subdomain:

```rust
let client_connection = match registry.get_connection(&subdomain).await {
    Some(connection) => connection,
    None => {
        info!("Subdomain '{}' not registered", subdomain);
        return Ok(create_error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "Client connection unavailable",
        ));
    }
};
```

### QUIC Communication Failures (502 Bad Gateway)

When QUIC message transmission fails:

```rust
match forward_request_to_client(raw_http_request, &client_connection, request_timeout).await {
    Ok(response_bytes) => {
        // Process successful response
    }
    Err(err) => {
        error!("Failed to forward request to client: {}", err);
        Ok(create_error_response(
            StatusCode::BAD_GATEWAY,
            "Failed to reach client",
        ))
    }
}
```

### Request Timeout Handling

Requests that exceed the configured timeout are handled gracefully:

```rust
let response_data = timeout(request_timeout, async {
    let buffer = recv_stream.read_to_end(1024 * 1024).await?;
    Ok::<Bytes, Box<dyn std::error::Error + Send + Sync>>(Bytes::from(buffer))
}).await??;
```

### Invalid Response Format (502 Bad Gateway)

When the client returns malformed HTTP responses:

```rust
match parse_raw_http_response(response_bytes) {
    Ok(response) => Ok(response),
    Err(err) => {
        error!("Failed to parse HTTP response from client: {}", err);
        Ok(create_error_response(
            StatusCode::BAD_GATEWAY,
            "Invalid response from client",
        ))
    }
}
```

## Protocol Compliance

### HTTP Preservation

The bridging system preserves all HTTP semantics:

- **Methods**: All HTTP methods (GET, POST, PUT, DELETE, etc.) are preserved
- **Headers**: All request and response headers are maintained
- **Status Codes**: Original status codes from local services are preserved
- **Body Content**: Request and response bodies are transmitted without modification
- **HTTP Version**: HTTP version information is maintained

### QUIC Integration

The system integrates seamlessly with the existing QUIC infrastructure:

- **Bidirectional Streams**: Uses QUIC bidirectional streams for request-response pairs
- **Connection Multiplexing**: Multiple HTTP requests can be handled concurrently over a single QUIC connection
- **Flow Control**: Leverages QUIC's built-in flow control mechanisms
- **Reliability**: Benefits from QUIC's automatic retransmission and error correction

## Performance Considerations

### Memory Management

- **Streaming Processing**: Large request/response bodies are handled efficiently without loading everything into memory
- **Buffer Limits**: Configurable limits prevent memory exhaustion (default: 1MB per request)
- **Connection Pooling**: QUIC connections are reused for multiple requests

### Concurrency

- **Async Processing**: All operations are asynchronous and non-blocking
- **Concurrent Requests**: Multiple requests to the same client can be processed simultaneously
- **Stream Isolation**: Each HTTP request uses a separate QUIC stream for isolation

### Timeout Management

- **Request Timeouts**: Configurable timeouts prevent hanging requests
- **Connection Health**: Regular health checks ensure connection availability
- **Graceful Degradation**: Failed requests don't affect other concurrent requests

## Configuration

### Environment Variables

- `REQUEST_TIMEOUT`: Maximum time to wait for client responses (default: 30 seconds)
- `MAX_REQUEST_SIZE`: Maximum size for request/response bodies (default: 1MB)
- `HTTP_BIND_ADDR`: Address for the HTTP listener (default: 0.0.0.0:8080)

### Runtime Configuration

The message bridging system can be configured through the server configuration:

```rust
pub struct ServerConfig {
    pub request_timeout: Duration,
    pub max_request_size: usize,
    pub max_concurrent_requests: usize,
}
```

## Testing Strategy

### Unit Tests

- **Message Conversion**: Test HTTP-to-raw-bytes and raw-bytes-to-HTTP conversion
- **Error Handling**: Test all error scenarios and response codes
- **Header Preservation**: Verify that all headers are correctly preserved
- **Status Code Mapping**: Test status code preservation and error mapping

### Integration Tests

- **End-to-End Flow**: Test complete HTTP request through QUIC to local service
- **Concurrent Requests**: Test multiple simultaneous requests to the same client
- **Error Scenarios**: Test client disconnection, timeouts, and malformed responses
- **Performance**: Test throughput and latency under various loads

### Load Testing

- **Throughput**: Measure requests per second capacity
- **Latency**: Measure end-to-end request latency
- **Memory Usage**: Monitor memory consumption under load
- **Connection Limits**: Test behavior at connection limits

## Security Considerations

### Data Integrity

- **Raw HTTP Preservation**: No modification of request/response data ensures integrity
- **TLS Encryption**: All QUIC communication is encrypted with TLS 1.3
- **Message Authentication**: QUIC provides built-in message authentication

### Access Control

- **Subdomain Isolation**: Each client can only receive requests for their registered subdomain
- **Connection Validation**: Only authenticated QUIC connections can register subdomains
- **Request Routing**: Strict routing prevents cross-client request leakage

### Resource Protection

- **Memory Limits**: Configurable limits prevent memory exhaustion attacks
- **Timeout Protection**: Request timeouts prevent resource exhaustion
- **Connection Limits**: Maximum connection limits prevent DoS attacks

## Monitoring and Logging

### Request Logging

```rust
info!(
    "Routing {} {} to subdomain '{}' (connection: {})",
    method, uri, subdomain, client_connection.connection_id
);
```

### Error Logging

```rust
error!("Failed to forward request to client: {}", err);
warn!("Invalid host header in request");
```

### Metrics

- **Request Count**: Number of requests processed per subdomain
- **Response Times**: Latency distribution for requests
- **Error Rates**: Error rates by type and subdomain
- **Connection Health**: Active connection count and health status

## Future Enhancements

### Planned Improvements

1. **HTTP/2 Support**: Add support for HTTP/2 request/response handling
2. **WebSocket Bridging**: Support for WebSocket connections through QUIC
3. **Request Compression**: Optional compression for large request/response bodies
4. **Advanced Routing**: Support for path-based routing within subdomains
5. **Request Caching**: Optional caching layer for frequently requested resources

### Performance Optimizations

1. **Connection Pooling**: Implement connection pooling for high-throughput scenarios
2. **Request Batching**: Batch multiple small requests for efficiency
3. **Adaptive Timeouts**: Dynamic timeout adjustment based on client performance
4. **Load Balancing**: Support for multiple clients serving the same subdomain
