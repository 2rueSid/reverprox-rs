# TCP Proxy Implementation and Error Handling

## Overview

The TCP proxy functionality is responsible for forwarding raw HTTP requests from the QUIC connection to local HTTP services and capturing the responses to send back through the QUIC tunnel. This component implements the core proxying logic that enables the reverse proxy utility to work with any HTTP service without requiring HTTP parsing or modification.

## Architecture

The TCP proxy operates as a bridge between the QUIC message protocol and local HTTP services:

```
QUIC Message::Data (HTTP Request) → TCP Proxy → Local HTTP Service
Local HTTP Service → TCP Proxy → QUIC Message::Data (HTTP Response)
```

## Implementation Components

### 1. TCP Proxy Module (`client/src/tcp_proxy.rs`)

The main TCP proxy module provides the following functionality:

#### Core Functions

- `forward_http_request(request_data: Bytes, local_addr: SocketAddr) -> Result<Bytes, ProxyError>`

  - Forwards raw HTTP request data to local service
  - Returns raw HTTP response data
  - Handles connection establishment and cleanup

- `create_error_response(status_code: u16, message: &str) -> Bytes`
  - Creates properly formatted HTTP error responses
  - Used for 502 Bad Gateway and 504 Gateway Timeout responses

#### Error Types

```rust
#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    #[error("Connection refused: local service not available")]
    ConnectionRefused,

    #[error("Connection timeout: local service did not respond in time")]
    Timeout,

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Invalid HTTP data: {0}")]
    InvalidHttp(String),
}
```

### 2. HTTP Response Generation

The proxy generates appropriate HTTP error responses when local services are unavailable:

#### 502 Bad Gateway

Generated when:

- Local service connection is refused
- Local service is not running
- Network connectivity issues to local service

```http
HTTP/1.1 502 Bad Gateway
Content-Type: text/plain
Content-Length: 21
Connection: close

Service Unavailable
```

#### 504 Gateway Timeout

Generated when:

- Local service accepts connection but doesn't respond within timeout
- Local service responds too slowly

```http
HTTP/1.1 504 Gateway Timeout
Content-Type: text/plain
Content-Length: 15
Connection: close

Request Timeout
```

## Error Handling Strategy

### Connection Failures

1. **Connection Refused (ECONNREFUSED)**

   - Local service is not running on specified port
   - Return HTTP 502 Bad Gateway
   - Log error with local address and port

2. **Connection Timeout**

   - Local service doesn't accept connection within timeout (5 seconds)
   - Return HTTP 504 Gateway Timeout
   - Log timeout event

3. **Network Unreachable**
   - Invalid local address or network issues
   - Return HTTP 502 Bad Gateway
   - Log network error details

### Data Transfer Failures

1. **Write Failures**

   - Error sending HTTP request to local service
   - Close connection and return HTTP 502 Bad Gateway
   - Log write error details

2. **Read Failures**

   - Error reading HTTP response from local service
   - Return HTTP 502 Bad Gateway if no data received
   - Return partial response if some data was received

3. **Incomplete Responses**
   - Local service closes connection before sending complete response
   - Return what was received (may be partial HTTP response)
   - Log incomplete response warning

### Timeout Configuration

- **Connection Timeout**: 5 seconds
- **Read Timeout**: 30 seconds
- **Write Timeout**: 10 seconds

These timeouts ensure responsive error handling while allowing reasonable time for local services to process requests.

## Raw HTTP Forwarding

The TCP proxy forwards HTTP requests and responses as raw bytes without parsing or modification:

### Request Forwarding

1. Receive raw HTTP request bytes from QUIC Message::Data
2. Establish TCP connection to local service
3. Write complete HTTP request data to TCP stream
4. Flush the stream to ensure data is sent

### Response Capture

1. Read all available data from TCP stream
2. Continue reading until connection is closed by local service
3. Capture complete HTTP response including headers and body
4. Return raw response bytes for QUIC transmission

### Benefits of Raw Forwarding

- **Maximum Compatibility**: Works with any HTTP service
- **Minimal Processing**: No parsing overhead
- **Protocol Preservation**: Maintains all HTTP features and extensions
- **Debugging Friendly**: Easy to inspect raw HTTP traffic

## Integration with QUIC Protocol

### Message Flow

1. **Incoming Request**

   ```rust
   // Receive QUIC Message with HTTP request data
   let message = Message::decode(&quic_data)?;
   if message.message_type == MessageType::Data {
       let response_data = tcp_proxy::forward_http_request(
           message.payload,
           local_service_addr
       ).await?;

       // Send response back via QUIC
       let response_msg = Message::new(
           MessageType::Data,
           message.connection_id,
           response_data
       );
   }
   ```

2. **Error Response**
   ```rust
   // Handle proxy errors
   match tcp_proxy::forward_http_request(request_data, local_addr).await {
       Ok(response) => response,
       Err(ProxyError::ConnectionRefused) => {
           tcp_proxy::create_error_response(502, "Service Unavailable")
       },
       Err(ProxyError::Timeout) => {
           tcp_proxy::create_error_response(504, "Request Timeout")
       },
       Err(e) => {
           tcp_proxy::create_error_response(502, &format!("Proxy Error: {}", e))
       }
   }
   ```

## Testing Strategy

### Unit Tests

1. **Mock Local HTTP Service**

   - Create test HTTP server for controlled responses
   - Test various HTTP methods, headers, and body sizes
   - Verify raw HTTP preservation

2. **Error Condition Testing**

   - Test connection refused scenarios
   - Test timeout scenarios
   - Test partial response handling

3. **HTTP Response Generation**
   - Test 502 and 504 error response formatting
   - Verify proper HTTP headers and status codes

### Integration Tests

1. **End-to-End Flow**

   - Test complete QUIC → TCP → HTTP → TCP → QUIC flow
   - Verify request/response data integrity
   - Test with real HTTP services (nginx, simple HTTP servers)

2. **Concurrent Request Handling**
   - Test multiple simultaneous requests to same local service
   - Verify proper connection management
   - Test resource cleanup

## Performance Considerations

### Connection Management

- Use connection pooling for high-traffic scenarios
- Implement proper connection cleanup to prevent resource leaks
- Monitor file descriptor usage

### Memory Management

- Stream large HTTP responses to avoid memory exhaustion
- Use buffered I/O for efficient data transfer
- Implement backpressure for large payloads

### Monitoring and Logging

- Log connection establishment and teardown
- Track request/response sizes and timing
- Monitor error rates and types for debugging

## Security Considerations

### Data Handling

- No persistent storage of HTTP request/response data
- Memory-only processing to avoid data leakage
- Proper cleanup of sensitive data from memory

### Local Service Access

- Only connect to localhost addresses for security
- Validate local port ranges
- No external network access from proxy

### Error Information Disclosure

- Generic error messages to external clients
- Detailed error logging for local debugging
- No sensitive information in HTTP error responses
