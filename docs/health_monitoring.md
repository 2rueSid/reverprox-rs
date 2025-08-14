# Health Monitoring and Reconnection Strategies

This document describes the health monitoring system and automatic reconnection strategies used to maintain reliable connections between the reverse proxy client and server.

## Overview

The health monitoring system ensures that QUIC connections remain active and responsive by:

- Implementing periodic ping/pong health checks
- Detecting connection failures and unresponsive clients
- Providing automatic reconnection with exponential backoff
- Managing connection lifecycle and cleanup

## Architecture

### Components

#### Server-Side Health Monitoring

The server implements active health monitoring through:

- **PingManager**: Sends periodic ping messages to all connected clients
- **ConnectionHealthTracker**: Monitors client response times and connection status
- **CleanupManager**: Removes unresponsive or failed connections

#### Client-Side Health Monitoring

The client implements responsive health monitoring through:

- **PongResponder**: Responds to server ping messages
- **ConnectionMonitor**: Detects connection failures and triggers reconnection
- **ReconnectionManager**: Handles automatic reconnection with backoff strategy

## Health Check Protocol

### 1. Ping Message Flow

The server initiates health checks by sending ping messages:

1. Server sends `MessageType::Ping` to each connected client
2. Client receives ping and immediately responds with `MessageType::Pong`
3. Server measures round-trip time and updates connection health status
4. Process repeats at configured intervals

### 2. Health Check Timing

- **Ping Interval**: 30 seconds (configurable via `REVERPROX_HEALTH_CHECK_INTERVAL`)
- **Response Timeout**: 10 seconds (configurable via `REVERPROX_PING_TIMEOUT`)
- **Failure Threshold**: 3 consecutive missed pongs before marking connection as unhealthy

### 3. Connection Status States

- **Healthy**: Client responds to pings within timeout period
- **Warning**: Client missed 1-2 consecutive pings
- **Unhealthy**: Client missed 3+ consecutive pings
- **Failed**: Connection is closed or unresponsive

## Server-Side Implementation

### Ping Manager

```rust
pub struct PingManager {
    connections: Arc<RwLock<ConnectionRegistry>>,
    ping_interval: Duration,
    ping_timeout: Duration,
    failure_threshold: u32,
}
```

#### Key Functions

- `start_health_monitoring()`: Begins periodic ping cycle
- `send_ping_to_client()`: Sends ping to specific client
- `handle_pong_response()`: Processes pong responses and updates health status
- `cleanup_unhealthy_connections()`: Removes failed connections

### Health Check Process

1. **Periodic Ping Cycle**:

   - Every 30 seconds, iterate through all active connections
   - Send ping message to each client
   - Start timeout timer for each ping

2. **Response Handling**:

   - When pong received, update connection health status
   - Reset failure counter for responsive clients
   - Update last activity timestamp

3. **Failure Detection**:
   - If no pong received within timeout, increment failure counter
   - After threshold failures, mark connection as unhealthy
   - Trigger connection cleanup process

### Connection Cleanup

When a connection is marked as unhealthy:

1. Remove connection from active registry
2. Free associated subdomain mapping
3. Close QUIC connection resources
4. Log cleanup event with connection details

## Client-Side Implementation

### Pong Responder

```rust
pub struct PongResponder {
    connection: Connection,
    response_timeout: Duration,
}
```

#### Key Functions

- `handle_ping_message()`: Processes incoming ping messages
- `send_pong_response()`: Sends immediate pong response
- `monitor_connection_health()`: Detects connection failures

### Ping Response Process

1. **Message Reception**:

   - Client receives `MessageType::Ping` from server
   - Extract ping ID and timestamp from message

2. **Immediate Response**:

   - Create `MessageType::Pong` with matching ping ID
   - Send pong response immediately (target: <1ms)
   - Log ping/pong activity in debug mode

3. **Health Monitoring**:
   - Track ping frequency to detect server health
   - Monitor own response times
   - Detect connection degradation

## Automatic Reconnection

### Reconnection Strategy

The client implements exponential backoff reconnection:

1. **Initial Failure Detection**:

   - QUIC connection closed unexpectedly
   - Ping timeout from server side
   - Network error during message transmission

2. **Backoff Calculation**:

   - Base delay: 2 seconds (configurable via `REVERPROX_RECONNECT_DELAY`)
   - Maximum delay: 300 seconds (5 minutes)
   - Backoff multiplier: 2.0
   - Jitter: ±25% to prevent thundering herd

3. **Reconnection Attempts**:
   - Maximum attempts: 5 (configurable via `REVERPROX_RECONNECT_ATTEMPTS`)
   - Reset attempt counter on successful connection
   - Exponential backoff between attempts

### Reconnection Manager

```rust
pub struct ReconnectionManager {
    config: ClientConfig,
    attempt_count: u32,
    last_attempt: Instant,
    backoff_delay: Duration,
}
```

#### Key Functions

- `should_attempt_reconnection()`: Determines if reconnection should be attempted
- `calculate_backoff_delay()`: Computes next reconnection delay
- `attempt_reconnection()`: Executes reconnection logic
- `reset_backoff()`: Resets backoff state on successful connection

### Reconnection Process

1. **Failure Detection**:

   - Connection error detected
   - Start reconnection timer
   - Log disconnection event

2. **Backoff Calculation**:

   ```
   delay = base_delay * (multiplier ^ attempt_count)
   jitter = delay * (random(-0.25, 0.25))
   final_delay = min(delay + jitter, max_delay)
   ```

3. **Reconnection Attempt**:

   - Wait for calculated delay
   - Attempt to establish new QUIC connection
   - Send new InitializationMessage
   - Resume normal operation on success

4. **Failure Handling**:
   - Increment attempt counter
   - Calculate next backoff delay
   - Retry until max attempts reached
   - Exit with error if all attempts fail

## Configuration

### Environment Variables

#### Server Configuration

- `REVERPROX_HEALTH_CHECK_INTERVAL`: Ping interval in seconds (default: 30)
- `REVERPROX_PING_TIMEOUT`: Pong response timeout in seconds (default: 10)
- `REVERPROX_FAILURE_THRESHOLD`: Consecutive failures before cleanup (default: 3)

#### Client Configuration

- `REVERPROX_RECONNECT_ATTEMPTS`: Maximum reconnection attempts (default: 5)
- `REVERPROX_RECONNECT_DELAY`: Base reconnection delay in seconds (default: 2)
- `REVERPROX_MAX_RECONNECT_DELAY`: Maximum reconnection delay in seconds (default: 300)

### Default Values

```rust
pub const DEFAULT_HEALTH_CHECK_INTERVAL: Duration = Duration::from_secs(30);
pub const DEFAULT_PING_TIMEOUT: Duration = Duration::from_secs(10);
pub const DEFAULT_FAILURE_THRESHOLD: u32 = 3;
pub const DEFAULT_RECONNECT_ATTEMPTS: u32 = 5;
pub const DEFAULT_RECONNECT_DELAY: Duration = Duration::from_secs(2);
pub const DEFAULT_MAX_RECONNECT_DELAY: Duration = Duration::from_secs(300);
```

## Error Handling

### Server-Side Errors

- **Ping Send Failure**: Log error, mark connection for cleanup
- **Connection Registry Lock**: Retry with timeout, log contention
- **Resource Exhaustion**: Implement connection limits and cleanup

### Client-Side Errors

- **Pong Send Failure**: Attempt immediate reconnection
- **Network Unreachable**: Use exponential backoff with longer delays
- **Authentication Failure**: Exit with clear error message

## Monitoring and Logging

### Health Check Events

- Ping sent/received with timestamps
- Pong response times and success rates
- Connection health status changes
- Cleanup events with reasons

### Reconnection Events

- Connection failure detection
- Reconnection attempts with backoff delays
- Successful reconnections
- Final failure after max attempts

### Metrics

- Average ping response times
- Connection uptime statistics
- Reconnection success rates
- Health check failure patterns

## Testing Strategy

### Unit Tests

- Ping/pong message handling
- Backoff delay calculations
- Connection health state transitions
- Cleanup logic verification

### Integration Tests

- End-to-end health check flow
- Connection failure and recovery scenarios
- Multiple client health monitoring
- Resource cleanup verification

### Failure Simulation Tests

- Network partition scenarios
- Server restart handling
- Client crash recovery
- High latency conditions

## Performance Considerations

### Resource Usage

- Minimal CPU overhead for health checks
- Efficient connection state management
- Bounded memory usage for connection tracking
- Optimized ping/pong message serialization

### Scalability

- Health check frequency scales with connection count
- Parallel ping processing for multiple clients
- Efficient cleanup of failed connections
- Connection pooling for high-throughput scenarios

### Network Efficiency

- Lightweight ping/pong messages
- Batched health check operations
- Adaptive ping intervals based on connection stability
- Minimal bandwidth overhead

## Security Considerations

### Health Check Security

- Ping/pong messages use same encryption as data messages
- Connection ID validation for pong responses
- Rate limiting for ping message processing
- Protection against ping flooding attacks

### Reconnection Security

- Full TLS handshake on reconnection
- Certificate validation on each connection attempt
- Protection against connection hijacking
- Secure handling of authentication credentials

## Troubleshooting

### Common Issues

1. **High Ping Response Times**:

   - Check network latency between client and server
   - Monitor server CPU and memory usage
   - Verify QUIC connection quality

2. **Frequent Reconnections**:

   - Investigate network stability
   - Check firewall/NAT configuration
   - Monitor connection error patterns

3. **Health Check Failures**:
   - Verify client responsiveness
   - Check for resource exhaustion
   - Monitor connection state consistency

### Debug Information

- Connection health status dumps
- Ping/pong timing statistics
- Reconnection attempt logs
- Network error details
