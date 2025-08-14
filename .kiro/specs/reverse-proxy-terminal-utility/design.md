# Design Document

## Overview

The reverse proxy terminal utility is designed as a self-hosted alternative to ngrok, enabling developers to expose local HTTP services to the internet through a secure QUIC tunnel. The system consists of two main components: a cloud-hosted server that accepts public HTTP requests and a local client that establishes a persistent QUIC connection to proxy requests to local services.

The architecture leverages the existing message protocol and QUIC implementation, extending it to handle HTTP request/response proxying with raw TCP forwarding for maximum compatibility and minimal processing overhead.

## Architecture

### High-Level Architecture

```mermaid
graph TB
    User[Internet User] -->|HTTP Request| Server[Cloud Server]
    Server -->|QUIC Message::Data| Client[Local Client]
    Client -->|Raw HTTP over TCP| LocalApp[Local HTTP Service]
    LocalApp -->|HTTP Response| Client
    Client -->|QUIC Message::Data| Server
    Server -->|HTTP Response| User
    
    subgraph "Cloud Infrastructure"
        Server
        HTTPListener[HTTP Listener]
        QUICEndpoint[QUIC Endpoint]
        ConnectionManager[Connection Manager]
    end
    
    subgraph "Local Environment"
        Client
        CLIInterface[CLI Interface]
        TCPProxy[TCP Proxy]
        LocalApp
    end
```

### Component Interaction Flow

1. **Initialization Phase**: Client establishes QUIC connection and sends InitializationMessage
2. **Registration Phase**: Server maps subdomain to client connection
3. **Request Phase**: HTTP requests arrive at server, forwarded via QUIC to client
4. **Proxy Phase**: Client forwards raw HTTP to local service via TCP
5. **Response Phase**: Response flows back through the same path in reverse

## Components and Interfaces

### 1. Client Components

#### CLI Interface
- **Purpose**: Parse command line arguments and manage application lifecycle
- **Key Functions**:
  - Parse `reverprox <port> <subdomain>` command format
  - Support `--local` flag for local testing mode
  - Validate port numbers (1-65535) and subdomain format
  - Read configuration from environment variables
  - Display connection status and public URL
  - Handle graceful shutdown on SIGINT/SIGTERM

#### QUIC Client Manager
- **Purpose**: Manage persistent QUIC connection to server
- **Key Functions**:
  - Establish bidirectional QUIC connection using existing endpoint configuration
  - Send InitializationMessage with client and proxy target details
  - Handle connection lifecycle (connect, reconnect, disconnect)
  - Process incoming Data messages containing HTTP requests
  - Send Data messages containing HTTP responses

#### TCP Proxy
- **Purpose**: Forward raw HTTP between QUIC and local HTTP service
- **Key Functions**:
  - Accept raw HTTP requests from QUIC messages
  - Establish TCP connections to local HTTP service
  - Forward complete HTTP request data over TCP
  - Capture complete HTTP response data
  - Handle connection errors and timeouts

### 2. Server Components

#### HTTP Listener
- **Purpose**: Accept incoming HTTP requests from internet users
- **Key Functions**:
  - Listen on standard HTTP ports (80/443)
  - Extract subdomain from Host header
  - Route requests to appropriate client connections
  - Return HTTP responses to original requesters
  - Handle unregistered subdomains with 404 responses

#### Connection Manager
- **Purpose**: Manage client QUIC connections and subdomain mappings
- **Key Functions**:
  - Accept incoming QUIC connections
  - Process InitializationMessage to register subdomain mappings
  - Maintain active connection registry
  - Handle connection health checks via Ping/Pong
  - Clean up disconnected clients

#### QUIC Server Manager
- **Purpose**: Handle QUIC protocol communication with clients
- **Key Functions**:
  - Accept bidirectional QUIC streams
  - Send Data messages containing HTTP requests
  - Receive Data messages containing HTTP responses
  - Handle message encoding/decoding using existing protocol

### 3. Shared Components (Already Implemented)

#### Message Protocol
- **Current Implementation**: Complete message encoding/decoding system
- **Usage**: 
  - InitializationMessage for client registration
  - Data messages for HTTP request/response transport
  - Ping messages for connection health checks
  - Close messages for graceful disconnection

#### QUIC Infrastructure
- **Current Implementation**: Quinn-based QUIC endpoints with TLS
- **Usage**: Bidirectional streams for message transport

## Data Models

### Extended Configuration Models

#### ClientConfig
```rust
pub struct ClientConfig {
    pub server_endpoint: SocketAddr,  // From REVERPROX_SERVER_URL
    pub local_port: u16,
    pub subdomain: String,
    pub server_cert_path: Option<PathBuf>,
    pub reconnect_attempts: u32,
    pub reconnect_delay: Duration,
    pub local_mode: bool,  // --local flag for testing
}
```

#### Environment Variables
- `REVERPROX_SERVER_URL`: Server endpoint URL (e.g., "localhost:9003" for local testing)
- `REVERPROX_CERT_PATH`: Optional path to server certificate (for custom certificates)
- `REVERPROX_RECONNECT_ATTEMPTS`: Number of reconnection attempts (default: 5)
- `REVERPROX_RECONNECT_DELAY`: Delay between reconnection attempts in seconds (default: 2)

#### ServerConfig
```rust
pub struct ServerConfig {
    pub quic_bind_addr: SocketAddr,
    pub http_bind_addr: SocketAddr,
    pub tls_cert_path: PathBuf,
    pub tls_key_path: PathBuf,
    pub max_connections: usize,
    pub health_check_interval: Duration,
}
```

### Connection Management Models

#### ClientConnection
```rust
pub struct ClientConnection {
    pub connection_id: Uuid,
    pub subdomain: String,
    pub client_addr: SocketAddr,
    pub proxy_target: SocketAddr,
    pub quic_connection: Connection,
    pub last_ping: Instant,
    pub status: ConnectionStatus,
}
```

#### HTTPRequest/Response Containers
```rust
pub struct HTTPRequestData {
    pub raw_http: Bytes,
    pub request_id: Uuid,
}

pub struct HTTPResponseData {
    pub raw_http: Bytes,
    pub request_id: Uuid,
}
```

## Error Handling

### Client Error Scenarios

1. **Connection Failures**
   - QUIC connection timeout: Retry with exponential backoff
   - Server certificate validation failure: Display clear error message
   - Network unreachable: Provide network troubleshooting guidance

2. **Local Service Errors**
   - Port not available: Return HTTP 502 Bad Gateway
   - Connection refused: Return HTTP 502 Bad Gateway
   - Timeout: Return HTTP 504 Gateway Timeout

3. **Protocol Errors**
   - Invalid message format: Log error and continue
   - Unexpected message type: Log warning and ignore
   - Connection ID mismatch: Reject message

### Server Error Scenarios

1. **HTTP Request Handling**
   - Unregistered subdomain: Return HTTP 404 Not Found
   - Client connection unavailable: Return HTTP 503 Service Unavailable
   - QUIC send failure: Return HTTP 502 Bad Gateway

2. **Connection Management**
   - Duplicate subdomain registration: Reject with error message
   - Client timeout: Clean up connection and subdomain mapping
   - Resource exhaustion: Reject new connections with HTTP 503

## Testing Strategy

### Unit Testing

1. **Message Protocol Testing**
   - Verify encoding/decoding of all message types
   - Test error handling for malformed messages
   - Validate InitializationMessage serialization

2. **Configuration Testing**
   - Test CLI argument parsing with valid/invalid inputs
   - Verify configuration file loading and validation
   - Test default value handling

3. **TCP Proxy Testing**
   - Mock local HTTP service responses
   - Test raw HTTP forwarding accuracy
   - Verify error handling for connection failures

### Integration Testing

1. **Local Testing Setup**
   - Test with `REVERPROX_SERVER_URL=localhost:9003`
   - Verify `--local` flag functionality
   - Test environment variable configuration loading

2. **Client-Server Communication**
   - Test full QUIC connection establishment
   - Verify InitializationMessage processing
   - Test bidirectional message flow

3. **HTTP Proxying Flow**
   - End-to-end HTTP request/response flow
   - Test various HTTP methods and headers
   - Verify raw HTTP preservation
   - Test local HTTP service integration

4. **Connection Management**
   - Test multiple client connections
   - Verify subdomain conflict handling
   - Test connection cleanup on disconnect

### Performance Testing

1. **Throughput Testing**
   - Measure requests per second capacity
   - Test with various payload sizes
   - Monitor memory usage under load

2. **Latency Testing**
   - Measure end-to-end request latency
   - Compare with direct HTTP access
   - Test with concurrent connections

## Security Considerations

### Transport Security
- All QUIC communication uses TLS 1.3 encryption
- Server certificate validation on client side
- Self-signed certificates for development, proper CA certificates for production

### Access Control
- Subdomain-based isolation between clients
- Connection ID validation for message routing
- No authentication required for MVP (can be added later)

### Data Handling
- Raw HTTP forwarding without inspection or logging
- No persistent storage of request/response data
- Memory-only connection state management

## Implementation Notes

### Local Testing Strategy
For development and testing without cloud deployment:
1. **Local Server Setup**: Run both server and client on localhost
2. **Environment Configuration**: Set `REVERPROX_SERVER_URL=localhost:9003`
3. **Local Mode Flag**: Use `reverprox 3000 api --local` for local testing
4. **Certificate Handling**: Use self-signed certificates for local testing
5. **Port Management**: Server uses different ports for QUIC (9003) and HTTP (8080) locally

### Configuration Management
- **Environment-First**: All configuration via environment variables
- **No Config Files**: Eliminates configuration file complexity
- **Sensible Defaults**: Built-in defaults for optional settings
- **Validation**: Runtime validation of all environment variables

### Raw HTTP Forwarding Strategy
Following the MVP approach outlined in `docs/http_transport.md`, the system uses raw HTTP forwarding over TCP rather than HTTP parsing. This approach:
- Reduces implementation complexity
- Minimizes processing overhead
- Maintains full HTTP compatibility
- Simplifies debugging and troubleshooting

### Connection Lifecycle Management
- Clients maintain persistent QUIC connections
- Server implements health checks using existing Ping messages
- Automatic reconnection with exponential backoff
- Graceful shutdown handling for both client and server

### Scalability Considerations
- Connection pooling for handling multiple simultaneous requests
- Efficient message routing using connection ID lookup
- Memory-efficient handling of large HTTP payloads
- Configurable limits for connections and request sizes