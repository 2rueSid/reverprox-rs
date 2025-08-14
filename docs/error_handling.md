# Error Handling and Logging Configuration

This document describes the comprehensive error handling patterns and logging configuration used throughout the reverse proxy system to provide clear diagnostics and robust failure recovery.

## Overview

The error handling system provides:

- Descriptive error messages for common failure scenarios
- Structured logging with timestamps and context
- Verbose mode for detailed request/response flow information
- Consistent error reporting across client and server components
- Graceful degradation and recovery strategies

## Error Categories

### 1. Configuration Errors

Configuration errors occur during startup and prevent the application from running correctly.

#### Client Configuration Errors

- **Missing Server URL**: When `REVERPROX_SERVER_URL` is not set and `--local` flag is not used
- **Invalid Port Numbers**: Port values outside the range 1-65535
- **Invalid Subdomain Format**: Subdomains that don't meet DNS naming requirements
- **Certificate File Not Found**: When `REVERPROX_CERT_PATH` points to non-existent file
- **Invalid Environment Variables**: Malformed or out-of-range configuration values

#### Server Configuration Errors

- **TLS Certificate Issues**: Missing or invalid certificate/key files
- **Port Binding Failures**: Unable to bind to configured HTTP or QUIC ports
- **Invalid Configuration Values**: Out-of-range or malformed configuration parameters

### 2. Connection Errors

Connection errors occur during QUIC connection establishment and maintenance.

#### Client Connection Errors

- **Server Unreachable**: Network connectivity issues to the server
- **TLS Handshake Failure**: Certificate validation or TLS negotiation failures
- **Connection Timeout**: Server doesn't respond within timeout period
- **Authentication Failure**: Server rejects client connection
- **Subdomain Conflict**: Requested subdomain is already in use

#### Server Connection Errors

- **Connection Limit Exceeded**: Too many concurrent client connections
- **Invalid Client Message**: Malformed or unexpected message from client
- **Resource Exhaustion**: Server running out of memory or file descriptors

### 3. Runtime Errors

Runtime errors occur during normal operation and request processing.

#### HTTP Proxy Errors

- **Local Service Unreachable**: Target local service is not running or unreachable
- **Local Service Timeout**: Local service doesn't respond within timeout
- **Invalid HTTP Response**: Malformed response from local service
- **Request Too Large**: HTTP request exceeds size limits
- **QUIC Send Failure**: Unable to send data over QUIC connection

#### Health Monitoring Errors

- **Ping Timeout**: Client doesn't respond to ping within timeout
- **Connection Lost**: QUIC connection unexpectedly closed
- **Health Check Failure**: Repeated health check failures

## Error Message Format

### Standard Error Format

All error messages follow a consistent format:

```
[TIMESTAMP] [LEVEL] [COMPONENT] [ERROR_CODE]: Error description
Context: Additional context information
Suggestion: Recommended action to resolve the issue
```

Example:

```
[2024-01-15T10:30:45Z] [ERROR] [CLIENT] [CONN_001]: Failed to connect to server
Context: Server endpoint 'proxy.example.com:9003', attempt 3/5
Suggestion: Check network connectivity and server status
```

### Error Codes

Error codes provide programmatic identification of error types:

#### Client Error Codes (CONN_xxx)

- `CONN_001`: Server connection failure
- `CONN_002`: TLS handshake failure
- `CONN_003`: Authentication failure
- `CONN_004`: Subdomain conflict
- `CONN_005`: Connection timeout

#### Server Error Codes (SERV_xxx)

- `SERV_001`: Client registration failure
- `SERV_002`: HTTP routing failure
- `SERV_003`: Resource exhaustion
- `SERV_004`: Invalid client message
- `SERV_005`: Connection cleanup failure

#### Proxy Error Codes (PRXY_xxx)

- `PRXY_001`: Local service unreachable
- `PRXY_002`: Local service timeout
- `PRXY_003`: Invalid HTTP response
- `PRXY_004`: Request size exceeded
- `PRXY_005`: QUIC transmission failure

## Logging Configuration

### Log Levels

The system supports multiple log levels for different verbosity requirements:

#### ERROR

Critical errors that prevent normal operation:

- Connection failures
- Configuration errors
- Resource exhaustion
- Service unavailability

#### WARN

Warning conditions that don't prevent operation but indicate potential issues:

- Reconnection attempts
- Health check failures
- Performance degradation
- Resource usage warnings

#### INFO

General operational information:

- Connection establishment/termination
- Subdomain registration
- Request routing events
- Configuration loading

#### DEBUG

Detailed diagnostic information:

- Message serialization/deserialization
- Connection state changes
- Performance metrics
- Internal component interactions

#### TRACE

Extremely detailed information for troubleshooting:

- Individual message contents
- Timing measurements
- Memory allocation details
- Network packet information

### Environment Variables

#### Log Level Configuration

- `REVERPROX_LOG_LEVEL`: Set global log level (ERROR, WARN, INFO, DEBUG, TRACE)
- `REVERPROX_LOG_FORMAT`: Set log format (JSON, PLAIN, STRUCTURED)
- `REVERPROX_LOG_FILE`: Optional log file path (default: stderr)

#### Verbose Mode Configuration

- `REVERPROX_VERBOSE`: Enable verbose request/response logging (true/false)
- `REVERPROX_TRACE_REQUESTS`: Enable detailed request tracing (true/false)
- `REVERPROX_LOG_PERFORMANCE`: Enable performance metrics logging (true/false)

### Log Format Options

#### Plain Text Format

```
2024-01-15T10:30:45Z INFO [CLIENT] Connection established to proxy.example.com:9003
2024-01-15T10:30:45Z INFO [CLIENT] Registered subdomain 'api' -> http://localhost:3000
```

#### JSON Format

```json
{
  "timestamp": "2024-01-15T10:30:45Z",
  "level": "INFO",
  "component": "CLIENT",
  "message": "Connection established",
  "context": {
    "server": "proxy.example.com:9003",
    "subdomain": "api",
    "local_port": 3000
  }
}
```

#### Structured Format

```
[2024-01-15T10:30:45Z] INFO CLIENT: Connection established
  server: proxy.example.com:9003
  subdomain: api
  local_port: 3000
```

## Verbose Mode

### Request/Response Tracing

When verbose mode is enabled (`REVERPROX_VERBOSE=true`), the system logs detailed information about HTTP request/response flow:

#### Request Logging

```
[2024-01-15T10:30:46Z] TRACE [PROXY] HTTP Request received
  method: GET
  path: /api/users
  headers: {
    "Host": "api.reverprox.com",
    "User-Agent": "curl/7.68.0",
    "Accept": "*/*"
  }
  body_size: 0 bytes
  client_ip: 203.0.113.42
```

#### Response Logging

```
[2024-01-15T10:30:46Z] TRACE [PROXY] HTTP Response sent
  status: 200 OK
  headers: {
    "Content-Type": "application/json",
    "Content-Length": "156"
  }
  body_size: 156 bytes
  response_time: 45ms
```

### Performance Metrics

Verbose mode includes performance metrics for monitoring system health:

#### Connection Metrics

```
[2024-01-15T10:30:47Z] DEBUG [METRICS] Connection statistics
  active_connections: 5
  total_requests: 1247
  avg_response_time: 67ms
  error_rate: 0.2%
```

#### Resource Usage

```
[2024-01-15T10:30:47Z] DEBUG [METRICS] Resource usage
  memory_usage: 45.2MB
  cpu_usage: 12.3%
  open_file_descriptors: 23
  network_bytes_sent: 2.1MB
  network_bytes_received: 1.8MB
```

## Error Recovery Strategies

### Automatic Recovery

The system implements automatic recovery for transient errors:

#### Connection Recovery

- Exponential backoff reconnection for network failures
- Automatic subdomain re-registration after reconnection
- Health check recovery after temporary failures

#### Request Recovery

- Retry failed requests with exponential backoff
- Circuit breaker pattern for repeatedly failing local services
- Graceful degradation when local service is unavailable

### Manual Recovery

For persistent errors, the system provides clear guidance:

#### Configuration Issues

```
[ERROR] [CLIENT] [CONN_001]: Failed to connect to server
Context: Server endpoint 'invalid-server:9003'
Suggestion: Verify REVERPROX_SERVER_URL is correct and server is running
Recovery: Update environment variable and restart client
```

#### Service Issues

```
[ERROR] [PROXY] [PRXY_001]: Local service unreachable
Context: Target 'localhost:3000' connection refused
Suggestion: Ensure local service is running on port 3000
Recovery: Start local service or update port configuration
```

## Error Handling Implementation

### Client Error Handling

```rust
pub enum ClientError {
    Configuration(ConfigError),
    Connection(ConnectionError),
    Proxy(ProxyError),
    Network(NetworkError),
}

impl ClientError {
    pub fn error_code(&self) -> &'static str {
        match self {
            ClientError::Configuration(_) => "CONF_001",
            ClientError::Connection(_) => "CONN_001",
            ClientError::Proxy(_) => "PRXY_001",
            ClientError::Network(_) => "NET_001",
        }
    }

    pub fn user_message(&self) -> String {
        match self {
            ClientError::Configuration(e) => format!("Configuration error: {}", e),
            ClientError::Connection(e) => format!("Connection failed: {}", e),
            ClientError::Proxy(e) => format!("Proxy error: {}", e),
            ClientError::Network(e) => format!("Network error: {}", e),
        }
    }

    pub fn suggestion(&self) -> &'static str {
        match self {
            ClientError::Configuration(_) => "Check environment variables and configuration",
            ClientError::Connection(_) => "Verify server connectivity and credentials",
            ClientError::Proxy(_) => "Check local service availability",
            ClientError::Network(_) => "Check network connectivity and firewall settings",
        }
    }
}
```

### Server Error Handling

```rust
pub enum ServerError {
    Configuration(ConfigError),
    Registration(RegistrationError),
    Routing(RoutingError),
    Resource(ResourceError),
}

impl ServerError {
    pub fn error_code(&self) -> &'static str {
        match self {
            ServerError::Configuration(_) => "SERV_001",
            ServerError::Registration(_) => "SERV_002",
            ServerError::Routing(_) => "SERV_003",
            ServerError::Resource(_) => "SERV_004",
        }
    }

    pub fn http_status(&self) -> u16 {
        match self {
            ServerError::Configuration(_) => 500,
            ServerError::Registration(_) => 409,
            ServerError::Routing(_) => 404,
            ServerError::Resource(_) => 503,
        }
    }
}
```

## Testing Error Scenarios

### Unit Tests

Error handling unit tests verify:

- Proper error code assignment
- Clear error message generation
- Appropriate recovery suggestions
- Error serialization/deserialization

### Integration Tests

Integration tests cover:

- End-to-end error propagation
- Error recovery mechanisms
- Logging output verification
- Error handling under load

### Failure Injection Tests

Failure injection tests simulate:

- Network partitions and timeouts
- Resource exhaustion scenarios
- Invalid message handling
- Concurrent error conditions

## Monitoring and Alerting

### Error Metrics

The system exposes metrics for monitoring error rates:

- Error count by type and component
- Error rate trends over time
- Recovery success rates
- Mean time to recovery (MTTR)

### Log Analysis

Structured logging enables automated log analysis:

- Error pattern detection
- Performance regression identification
- Capacity planning insights
- Security incident detection

### Health Checks

Health check endpoints provide system status:

- Overall system health
- Component-specific status
- Error rate thresholds
- Resource utilization levels

## Security Considerations

### Error Information Disclosure

Error messages are designed to be helpful without revealing sensitive information:

- No internal system details in user-facing errors
- Sanitized error messages for external clients
- Detailed errors only in secure log files
- Rate limiting for error responses

### Log Security

Log files contain sensitive operational data:

- Secure log file permissions (600)
- Log rotation and retention policies
- Encrypted log transmission for remote logging
- Access control for log viewing

## Troubleshooting Guide

### Common Error Scenarios

#### "Connection refused" errors

1. Verify server is running and accessible
2. Check firewall and network configuration
3. Validate TLS certificates
4. Test with `--local` flag for local debugging

#### "Subdomain already in use" errors

1. Choose a different subdomain
2. Check for zombie connections on server
3. Wait for connection cleanup timeout
4. Contact server administrator if persistent

#### "Local service unreachable" errors

1. Verify local service is running
2. Check port number configuration
3. Test local service directly
4. Review firewall settings

### Debug Mode

Enable debug mode for detailed troubleshooting:

```bash
export REVERPROX_LOG_LEVEL=DEBUG
export REVERPROX_VERBOSE=true
export REVERPROX_TRACE_REQUESTS=true
reverprox 3000 myapp
```

### Log Analysis Tools

Recommended tools for log analysis:

- `grep` and `awk` for basic log filtering
- `jq` for JSON log parsing
- Log aggregation systems (ELK stack, Splunk)
- Custom monitoring dashboards

## Performance Impact

### Logging Overhead

The logging system is designed for minimal performance impact:

- Asynchronous logging to prevent blocking
- Configurable log levels to reduce overhead
- Efficient string formatting and serialization
- Log sampling for high-volume scenarios

### Error Handling Overhead

Error handling adds minimal overhead:

- Zero-cost error types using Rust's Result system
- Lazy error message formatting
- Efficient error propagation
- Minimal memory allocation for error objects

## Configuration Examples

### Production Configuration

```bash
# Minimal logging for production
export REVERPROX_LOG_LEVEL=WARN
export REVERPROX_LOG_FORMAT=JSON
export REVERPROX_LOG_FILE=/var/log/reverprox/client.log
export REVERPROX_VERBOSE=false
```

### Development Configuration

```bash
# Verbose logging for development
export REVERPROX_LOG_LEVEL=DEBUG
export REVERPROX_LOG_FORMAT=PLAIN
export REVERPROX_VERBOSE=true
export REVERPROX_TRACE_REQUESTS=true
export REVERPROX_LOG_PERFORMANCE=true
```

### Debugging Configuration

```bash
# Maximum verbosity for debugging
export REVERPROX_LOG_LEVEL=TRACE
export REVERPROX_LOG_FORMAT=STRUCTURED
export REVERPROX_VERBOSE=true
export REVERPROX_TRACE_REQUESTS=true
export REVERPROX_LOG_PERFORMANCE=true
export REVERPROX_LOG_FILE=debug.log
```
