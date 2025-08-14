# Connection Management and Subdomain Registration

This document describes how the reverse proxy server manages client connections and handles subdomain registration for routing HTTP requests to the appropriate clients.

## Overview

The connection management system is responsible for:

- Registering new client connections with subdomain mappings
- Detecting and preventing subdomain conflicts
- Maintaining active connection state
- Cleaning up disconnected clients
- Routing HTTP requests to the correct client based on subdomain

## Architecture

### Components

#### ConnectionRegistry

The `ConnectionRegistry` is the central component that manages all active client connections. It provides thread-safe operations for:

- Registering new connections
- Looking up connections by subdomain
- Removing disconnected connections
- Updating connection activity timestamps

#### ClientConnection

Each active client is represented by a `ClientConnection` struct containing:

- `connection_id`: Unique UUID identifying the connection
- `subdomain`: The registered subdomain for this client
- `quic_connection`: The active QUIC connection handle
- `last_activity`: Timestamp of the last activity for health monitoring

## Connection Registration Process

### 1. Initial Connection

When a client connects to the server:

1. Client establishes a QUIC connection to the server
2. Client sends an `InitializationMessage` containing:
   - Client IP and port
   - Local proxy target (host and port)
3. Server extracts connection details from the message

### 2. Subdomain Extraction

The server determines the subdomain for the client based on the CLI arguments provided by the client. The subdomain is extracted from the client's initialization request and used to create a unique routing identifier.

### 3. Conflict Detection

Before registering a new connection, the server checks if the requested subdomain is already in use:

- If the subdomain is available, the connection is registered
- If the subdomain is already taken, the server rejects the connection with an error message

### 4. Registration Confirmation

Upon successful registration:

- The connection is stored in the `ConnectionRegistry`
- The server sends a success response to the client
- The client receives confirmation and displays the public URL

## HTTP Request Routing

### 1. Subdomain Extraction

When an HTTP request arrives at the server:

1. The server extracts the `Host` header from the request
2. The subdomain is parsed from the host header (e.g., "api" from "api.reverprox.com")
3. The server looks up the corresponding client connection

### 2. Connection Lookup

The server queries the `ConnectionRegistry` to find the client connection associated with the subdomain:

- If found, the request is forwarded to the client
- If not found, a 404 Not Found response is returned

### 3. Request Forwarding

For valid subdomains:

1. The HTTP request is converted to raw HTTP bytes
2. The raw HTTP is wrapped in a QUIC `Data` message
3. The message is sent to the client via the QUIC connection
4. The server waits for the client's response

## Connection Cleanup

### 1. Graceful Disconnection

When a client gracefully disconnects:

1. Client sends a `Close` message
2. Server removes the connection from the registry
3. The subdomain becomes available for new connections

### 2. Connection Health Monitoring

The server monitors connection health through:

- Periodic ping messages to detect unresponsive clients
- Activity timestamps updated on each request
- Automatic cleanup of stale connections

### 3. Automatic Cleanup

Connections are automatically cleaned up when:

- The QUIC connection is closed or fails
- Health checks fail repeatedly
- The connection becomes unresponsive

## Error Handling

### Registration Errors

- **Subdomain Conflict**: Returns error message "Subdomain 'X' is already registered"
- **Invalid Subdomain**: Validates subdomain format and rejects invalid names
- **Connection Limit**: Rejects new connections when server capacity is reached

### Routing Errors

- **Subdomain Not Found**: Returns HTTP 404 for unregistered subdomains
- **Client Unavailable**: Returns HTTP 503 when client connection is lost
- **Request Timeout**: Returns HTTP 504 when client doesn't respond in time

## Configuration

### Environment Variables

- `REVERPROX_MAX_CONNECTIONS`: Maximum number of concurrent client connections
- `REVERPROX_HEALTH_CHECK_INTERVAL`: Interval for connection health checks
- `REVERPROX_CONNECTION_TIMEOUT`: Timeout for client responses

### Default Values

- Maximum connections: 1000
- Health check interval: 30 seconds
- Connection timeout: 30 seconds

## Security Considerations

### Subdomain Validation

- Subdomains must follow DNS naming conventions
- Special characters and reserved names are rejected
- Maximum subdomain length is enforced

### Connection Isolation

- Each client connection is isolated by subdomain
- No cross-client data access is possible
- Connection IDs provide additional security layer

### Resource Protection

- Connection limits prevent resource exhaustion
- Automatic cleanup prevents memory leaks
- Request size limits prevent abuse

## Implementation Details

### Thread Safety

The `ConnectionRegistry` uses `RwLock` for thread-safe access:

- Multiple readers can access connection data simultaneously
- Writers (registration/removal) have exclusive access
- Lock contention is minimized through efficient data structures

### Memory Management

- Connections are stored in a `HashMap` for O(1) lookup
- Automatic cleanup prevents memory leaks
- Connection objects are cloned for thread safety

### Performance Optimization

- Fast subdomain lookup using hash-based indexing
- Minimal locking for read operations
- Efficient connection state updates

## Testing Strategy

### Unit Tests

- Subdomain extraction and validation
- Connection registration and conflict detection
- Connection cleanup and removal
- Error handling scenarios

### Integration Tests

- End-to-end connection registration flow
- HTTP request routing with multiple clients
- Connection health monitoring and cleanup
- Concurrent connection handling

### Load Testing

- Maximum connection capacity testing
- Concurrent request handling performance
- Memory usage under high load
- Connection cleanup efficiency

## Monitoring and Logging

### Connection Events

- New connection registrations
- Subdomain conflicts and rejections
- Connection disconnections and cleanup
- Health check failures

### Metrics

- Active connection count
- Request routing statistics
- Error rates by type
- Connection lifetime statistics

### Debug Information

- Connection state dumps
- Subdomain mapping tables
- QUIC connection status
- Request routing traces
