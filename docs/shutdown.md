# Shutdown Procedures and Resource Cleanup

This document describes the graceful shutdown procedures and resource cleanup mechanisms implemented in the reverse proxy terminal utility.

## Overview

The shutdown system ensures that all resources are properly cleaned up when the client application terminates, whether through user intervention (Ctrl+C) or system signals. This includes QUIC connection cleanup, signal handling, and proper resource deallocation.

## Signal Handling

### Supported Signals

The client handles the following system signals for graceful shutdown:

- **SIGINT (Ctrl+C)**: User-initiated termination
- **SIGTERM**: System-initiated termination (e.g., from process managers)

### Signal Handler Implementation

The signal handler is implemented using Tokio's signal handling capabilities:

```rust
use tokio::signal;

async fn setup_signal_handlers() -> Result<()> {
    let mut sigint = signal::unix::signal(signal::unix::SignalKind::interrupt())?;
    let mut sigterm = signal::unix::signal(signal::unix::SignalKind::terminate())?;

    tokio::select! {
        _ = sigint.recv() => {
            println!("Received SIGINT, initiating graceful shutdown...");
        }
        _ = sigterm.recv() => {
            println!("Received SIGTERM, initiating graceful shutdown...");
        }
    }

    Ok(())
}
```

## Graceful Shutdown Process

### Shutdown Sequence

1. **Signal Reception**: Catch SIGINT/SIGTERM signals
2. **Connection Notification**: Send MessageType::Close to server
3. **Connection Cleanup**: Close QUIC connection and streams
4. **Resource Deallocation**: Clean up all allocated resources
5. **Process Termination**: Exit with appropriate status code

### Implementation Flow

```mermaid
graph TD
    A[Signal Received] --> B[Stop Connection Monitoring]
    B --> C[Send Close Message to Server]
    C --> D[Close QUIC Connection]
    D --> E[Clean Up Resources]
    E --> F[Exit Process]

    G[Connection Error] --> H[Automatic Cleanup]
    H --> I[Attempt Reconnection or Exit]
```

## MessageType::Close Handling

### Client-Side Close Message

When initiating shutdown, the client sends a Close message to notify the server:

```rust
pub async fn send_close_message(&self) -> Result<()> {
    if let Some(connection) = &self.connection {
        if let Some(connection_id) = self.connection_id {
            let close_message = Message::new(
                MessageType::Close,
                connection_id,
                Bytes::from_static(b"client_shutdown"),
            );

            let (mut send_stream, _) = connection.open_bi().await?;
            send_stream.write_all(&close_message.encode()).await?;
            send_stream.finish()?;

            println!("Sent close message to server");
        }
    }
    Ok(())
}
```

### Server-Side Close Message Handling

When the server receives a Close message, it should:

1. Remove the client from the connection registry
2. Free the associated subdomain mapping
3. Clean up any pending requests for that client
4. Close the QUIC connection

## QUIC Connection Cleanup

### Connection Termination

The QUIC connection cleanup involves:

1. **Stream Closure**: Close all active bidirectional streams
2. **Connection Close**: Properly close the QUIC connection
3. **Endpoint Cleanup**: Clean up the QUIC endpoint resources

```rust
pub async fn cleanup_connection(&mut self) -> Result<()> {
    // Send close message first
    if let Err(e) = self.send_close_message().await {
        eprintln!("Warning: Failed to send close message: {}", e);
    }

    // Close QUIC connection
    if let Some(connection) = &self.connection {
        connection.close(0u32.into(), b"client_shutdown");

        // Wait for connection to close gracefully
        let _ = tokio::time::timeout(
            Duration::from_secs(5),
            connection.closed()
        ).await;
    }

    // Clean up endpoint
    if let Some(endpoint) = &self.endpoint {
        endpoint.close(0u32.into(), b"client_shutdown");

        // Wait for endpoint to close
        let _ = tokio::time::timeout(
            Duration::from_secs(2),
            endpoint.wait_idle()
        ).await;
    }

    // Reset internal state
    self.connection = None;
    self.connection_id = None;
    self.endpoint = None;

    println!("Connection cleanup completed");
    Ok(())
}
```

## Resource Management

### Memory Management

- **Connection State**: Clear all connection-related state variables
- **Message Buffers**: Ensure all message buffers are properly dropped
- **Stream Handles**: Close all active stream handles

### File Descriptor Management

- **Socket Cleanup**: Ensure all UDP sockets are properly closed
- **TLS Resources**: Clean up TLS context and certificate stores
- **Async Runtime**: Properly shutdown the Tokio runtime

### Error Handling During Cleanup

```rust
pub async fn safe_cleanup(&mut self) {
    // Attempt cleanup with error handling
    if let Err(e) = self.cleanup_connection().await {
        eprintln!("Warning: Error during connection cleanup: {}", e);
    }

    // Force cleanup if graceful cleanup fails
    self.force_cleanup();
}

fn force_cleanup(&mut self) {
    self.connection = None;
    self.connection_id = None;
    self.endpoint = None;
    println!("Force cleanup completed");
}
```

## Testing Shutdown Scenarios

### Test Cases

1. **Normal Shutdown (SIGINT)**

   - User presses Ctrl+C
   - Verify close message is sent
   - Verify connection is properly closed
   - Verify process exits with code 0

2. **System Termination (SIGTERM)**

   - System sends SIGTERM
   - Verify graceful shutdown process
   - Verify resource cleanup

3. **Connection Loss During Shutdown**

   - Connection drops while sending close message
   - Verify fallback cleanup mechanisms
   - Verify process doesn't hang

4. **Timeout Scenarios**
   - Server doesn't respond to close message
   - Verify timeout handling
   - Verify forced cleanup

### Test Implementation

```rust
#[cfg(test)]
mod shutdown_tests {
    use super::*;
    use tokio::time::{sleep, Duration};

    #[tokio::test]
    async fn test_graceful_shutdown() {
        // Test implementation for graceful shutdown
        let mut manager = create_test_connection_manager();

        // Simulate signal reception
        let shutdown_result = manager.graceful_shutdown().await;

        assert!(shutdown_result.is_ok());
        assert!(manager.connection.is_none());
        assert!(manager.connection_id.is_none());
    }

    #[tokio::test]
    async fn test_force_cleanup() {
        // Test implementation for force cleanup
        let mut manager = create_test_connection_manager();

        manager.force_cleanup();

        assert!(manager.connection.is_none());
        assert!(manager.endpoint.is_none());
    }
}
```

## Configuration

### Shutdown Timeouts

The following timeouts are configurable:

- **Close Message Timeout**: 5 seconds (time to wait for close message to be sent)
- **Connection Close Timeout**: 5 seconds (time to wait for QUIC connection to close)
- **Endpoint Cleanup Timeout**: 2 seconds (time to wait for endpoint cleanup)

### Environment Variables

- `REVERPROX_SHUTDOWN_TIMEOUT`: Override default shutdown timeout (in seconds)
- `REVERPROX_FORCE_CLEANUP`: Enable force cleanup mode (bypasses graceful shutdown)

## Error Recovery

### Cleanup Failure Handling

If graceful cleanup fails:

1. Log the error with details
2. Attempt force cleanup
3. Exit with appropriate error code
4. Ensure no resources are leaked

### Resource Leak Prevention

- Use RAII patterns for resource management
- Implement Drop traits for custom resource types
- Use timeout mechanisms to prevent hanging
- Monitor resource usage during testing

## Best Practices

### Implementation Guidelines

1. **Always attempt graceful shutdown first**
2. **Implement timeout mechanisms for all cleanup operations**
3. **Log all cleanup steps for debugging**
4. **Use force cleanup as a fallback**
5. **Test shutdown scenarios thoroughly**

### Monitoring and Logging

- Log all shutdown events with timestamps
- Monitor resource usage during shutdown
- Track cleanup success/failure rates
- Alert on abnormal shutdown patterns

## Requirements Mapping

This implementation addresses the following requirements:

- **Requirement 1.5**: Graceful resource cleanup on termination
- **Requirement 7.3**: Proper error handling during shutdown
- **Requirement 8.3**: Resource management and cleanup

## Related Documentation

- [Connection Management](connection_management.md) - Connection lifecycle management
- [Health Monitoring](health_monitoring.md) - Connection health and monitoring
- [Error Handling](error_handling.md) - General error handling patterns
