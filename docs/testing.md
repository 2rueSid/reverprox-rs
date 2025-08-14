# Testing Documentation

## Overview

This document describes the testing procedures and integration test setup for the reverse proxy terminal utility. It covers both automated integration tests and manual testing procedures to verify the complete HTTP request flow from external clients through the proxy to local services.

## Test Environment Setup

### Prerequisites

1. **Rust Development Environment**

   ```bash
   # Ensure Rust is installed with cargo
   rustc --version
   cargo --version
   ```

2. **Local HTTP Test Service**

   ```bash
   # Simple HTTP server for testing (Python)
   python3 -m http.server 8000

   # Or using Node.js
   npx http-server -p 8000

   # Or create a simple Rust test server (see examples below)
   ```

3. **HTTP Client Tools**

   ```bash
   # Install curl for HTTP testing
   curl --version

   # Optional: Install httpie for better output formatting
   pip install httpie
   ```

### Building the Project

```bash
# Build all components
cargo build --release

# Build individual components
cargo build --release --package reverprox-server
cargo build --release --package reverprox-client
```

## Integration Test Setup

### 1. Local Testing Environment

The system supports local testing mode where both server and client run on the same machine:

```bash
# Terminal 1: Start the server
cd server
RUST_LOG=debug cargo run

# Terminal 2: Start a test HTTP service
python3 -m http.server 8000

# Terminal 3: Start the client in local mode
cd client
cargo run -- 8000 testapp --local
```

### 2. Environment Variables for Testing

Create a test environment configuration:

```bash
# For local testing
export REVERPROX_SERVER_URL="127.0.0.1:9003"
export REVERPROX_RECONNECT_ATTEMPTS="3"
export REVERPROX_RECONNECT_DELAY="1"
export RUST_LOG="debug"

# For production-like testing
export REVERPROX_SERVER_URL="your-server.com:9003"
export REVERPROX_CERT_PATH="/path/to/server.crt"
```

## Automated Integration Tests

### Test Structure

Integration tests are organized in the following structure:

```
tests/
├── integration/
│   ├── mod.rs
│   ├── client_server_flow.rs
│   ├── subdomain_routing.rs
│   ├── multiple_clients.rs
│   ├── error_scenarios.rs
│   └── local_mode.rs
├── fixtures/
│   ├── test_server.rs
│   └── mock_responses/
└── common/
    ├── mod.rs
    ├── test_utils.rs
    └── assertions.rs
```

### Running Integration Tests

```bash
# Run all integration tests
cargo test --test integration

# Run specific test modules
cargo test --test integration client_server_flow
cargo test --test integration subdomain_routing
cargo test --test integration multiple_clients

# Run with debug output
RUST_LOG=debug cargo test --test integration -- --nocapture

# Run tests with specific timeout
cargo test --test integration -- --test-timeout 30
```

### Test Categories

#### 1. Basic Client-Server Flow Tests

Tests the complete HTTP request flow:

```bash
# Test basic HTTP GET request
cargo test --test integration test_basic_http_get

# Test HTTP POST with body
cargo test --test integration test_http_post_with_body

# Test HTTP headers preservation
cargo test --test integration test_headers_preservation

# Test large payload handling
cargo test --test integration test_large_payload
```

#### 2. Subdomain Routing Tests

Tests subdomain-based request routing:

```bash
# Test single subdomain routing
cargo test --test integration test_single_subdomain

# Test multiple subdomain routing
cargo test --test integration test_multiple_subdomains

# Test subdomain conflict handling
cargo test --test integration test_subdomain_conflicts

# Test unregistered subdomain handling
cargo test --test integration test_unregistered_subdomain
```

#### 3. Multiple Client Tests

Tests concurrent client connections:

```bash
# Test multiple clients with different subdomains
cargo test --test integration test_multiple_clients

# Test client connection cleanup
cargo test --test integration test_client_disconnect_cleanup

# Test connection health monitoring
cargo test --test integration test_health_monitoring
```

#### 4. Error Scenario Tests

Tests error handling and recovery:

```bash
# Test local service unavailable
cargo test --test integration test_local_service_down

# Test client reconnection
cargo test --test integration test_client_reconnection

# Test server restart handling
cargo test --test integration test_server_restart
```

#### 5. Local Mode Tests

Tests local testing functionality:

```bash
# Test local mode flag
cargo test --test integration test_local_mode_flag

# Test local environment variables
cargo test --test integration test_local_env_vars

# Test local certificate handling
cargo test --test integration test_local_certificates
```

## Manual Testing Procedures

### 1. End-to-End HTTP Flow Test

**Objective**: Verify complete HTTP request flow from external client through proxy to local service.

**Steps**:

1. **Setup Test Environment**

   ```bash
   # Terminal 1: Start server
   cd server && cargo run

   # Terminal 2: Start local HTTP service
   echo '{"message": "Hello from local service"}' > test.json
   python3 -m http.server 8080

   # Terminal 3: Start client
   cd client && cargo run -- 8080 mytest --local
   ```

2. **Test HTTP GET Request**

   ```bash
   # Terminal 4: Test the proxy
   curl -v http://localhost:8080/test.json \
        -H "Host: mytest.localhost"

   # Expected: JSON response from local service
   # Verify: Complete headers and body are preserved
   ```

3. **Test HTTP POST Request**

   ```bash
   curl -v -X POST http://localhost:8080/ \
        -H "Host: mytest.localhost" \
        -H "Content-Type: application/json" \
        -d '{"test": "data"}'

   # Expected: POST request forwarded to local service
   # Verify: Request body and headers are preserved
   ```

4. **Verify Logs**
   - Check server logs for request routing
   - Check client logs for TCP proxy activity
   - Verify no errors in QUIC communication

### 2. Subdomain Routing Test

**Objective**: Verify that requests are correctly routed based on subdomain.

**Steps**:

1. **Setup Multiple Services**

   ```bash
   # Service 1 on port 8001
   echo 'Service 1' > service1.txt
   cd /tmp && python3 -m http.server 8001

   # Service 2 on port 8002
   echo 'Service 2' > service2.txt
   cd /tmp && python3 -m http.server 8002
   ```

2. **Start Multiple Clients**

   ```bash
   # Client 1
   cargo run -- 8001 app1 --local

   # Client 2 (in another terminal)
   cargo run -- 8002 app2 --local
   ```

3. **Test Routing**

   ```bash
   # Test app1 routing
   curl -H "Host: app1.localhost" http://localhost:8080/service1.txt
   # Expected: "Service 1"

   # Test app2 routing
   curl -H "Host: app2.localhost" http://localhost:8080/service2.txt
   # Expected: "Service 2"

   # Test unregistered subdomain
   curl -H "Host: unknown.localhost" http://localhost:8080/
   # Expected: 404 Not Found
   ```

### 3. Connection Management Test

**Objective**: Verify connection health monitoring and cleanup.

**Steps**:

1. **Test Connection Health**

   ```bash
   # Start client and monitor logs
   RUST_LOG=debug cargo run -- 8080 health --local

   # Verify: Ping messages in logs
   # Verify: Connection remains stable
   ```

2. **Test Client Disconnect**

   ```bash
   # Start client
   cargo run -- 8080 disconnect --local

   # Send test request
   curl -H "Host: disconnect.localhost" http://localhost:8080/

   # Stop client (Ctrl+C)
   # Send another request
   curl -H "Host: disconnect.localhost" http://localhost:8080/
   # Expected: 404 Not Found (subdomain cleaned up)
   ```

3. **Test Reconnection**

   ```bash
   # Start client with short reconnect delay
   REVERPROX_RECONNECT_DELAY=1 cargo run -- 8080 reconnect --local

   # Stop server briefly, then restart
   # Verify: Client reconnects automatically
   # Verify: Service becomes available again
   ```

### 4. Error Handling Test

**Objective**: Verify proper error handling and user feedback.

**Steps**:

1. **Test Local Service Down**

   ```bash
   # Start client pointing to non-existent service
   cargo run -- 9999 down --local

   # Send request
   curl -H "Host: down.localhost" http://localhost:8080/
   # Expected: 502 Bad Gateway
   ```

2. **Test Invalid Configuration**

   ```bash
   # Test invalid port
   cargo run -- 0 invalid
   # Expected: Clear error message

   # Test invalid subdomain
   cargo run -- 8080 -invalid
   # Expected: Clear error message

   # Test missing server URL
   unset REVERPROX_SERVER_URL
   cargo run -- 8080 test
   # Expected: Configuration error message
   ```

## Performance Testing

### Load Testing Setup

```bash
# Install load testing tools
cargo install drill  # Rust-based HTTP load tester
# or
pip install locust  # Python-based load tester
```

### Basic Load Test

```bash
# Start the full stack
# Server, local service, and client as above

# Run load test with drill
echo 'GET http://localhost:8080/
Host: loadtest.localhost' > load_test.txt

drill --benchmark load_test.txt --stats
```

### Concurrent Connection Test

```bash
# Test multiple concurrent clients
for i in {1..5}; do
  cargo run -- $((8000 + i)) client$i --local &
done

# Send concurrent requests
for i in {1..5}; do
  curl -H "Host: client$i.localhost" http://localhost:8080/ &
done
wait
```

## Test Data and Fixtures

### Mock HTTP Responses

Create test fixtures for consistent testing:

```bash
# Create test data directory
mkdir -p tests/fixtures/mock_responses

# JSON response
echo '{"status": "ok", "data": {"id": 1, "name": "test"}}' > tests/fixtures/mock_responses/api.json

# HTML response
echo '<html><body><h1>Test Page</h1></body></html>' > tests/fixtures/mock_responses/index.html

# Large payload (1MB)
dd if=/dev/zero of=tests/fixtures/mock_responses/large.bin bs=1024 count=1024
```

### Test Server Implementation

Simple Rust test server for consistent testing:

```rust
// tests/fixtures/test_server.rs
use std::io::prelude::*;
use std::net::{TcpListener, TcpStream};
use std::thread;

pub fn start_test_server(port: u16) -> std::thread::JoinHandle<()> {
    thread::spawn(move || {
        let listener = TcpListener::bind(format!("127.0.0.1:{}", port)).unwrap();

        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    handle_connection(stream);
                }
                Err(_) => {}
            }
        }
    })
}

fn handle_connection(mut stream: TcpStream) {
    let mut buffer = [0; 1024];
    stream.read(&mut buffer).unwrap();

    let response = "HTTP/1.1 200 OK\r\n\r\nHello from test server";
    stream.write(response.as_bytes()).unwrap();
    stream.flush().unwrap();
}
```

## Continuous Integration

### GitHub Actions Workflow

```yaml
# .github/workflows/integration-tests.yml
name: Integration Tests

on: [push, pull_request]

jobs:
  integration-tests:
    runs-on: ubuntu-latest

    steps:
      - uses: actions/checkout@v2

      - name: Install Rust
        uses: actions-rs/toolchain@v1
        with:
          toolchain: stable

      - name: Build project
        run: cargo build --release

      - name: Run integration tests
        run: cargo test --test integration

      - name: Run load tests
        run: |
          # Start services in background
          cargo run --bin reverprox-server &
          python3 -m http.server 8080 &
          sleep 2

          # Run client and test
          timeout 30 cargo run --bin reverprox-client -- 8080 ci-test --local &
          sleep 2

          # Test the connection
          curl -f -H "Host: ci-test.localhost" http://localhost:8080/
```

## Troubleshooting Test Issues

### Common Test Failures

1. **Port Already in Use**

   ```bash
   # Find and kill processes using test ports
   lsof -ti:8080 | xargs kill -9
   lsof -ti:9003 | xargs kill -9
   ```

2. **Certificate Issues in Local Mode**

   ```bash
   # Regenerate test certificates
   cd server && cargo run --example generate_cert
   ```

3. **Timing Issues**

   ```bash
   # Increase test timeouts
   export TEST_TIMEOUT=30
   cargo test --test integration -- --test-timeout 30
   ```

4. **Log Analysis**
   ```bash
   # Enable detailed logging for debugging
   RUST_LOG=trace cargo test --test integration -- --nocapture
   ```

### Test Environment Cleanup

```bash
# Kill all test processes
pkill -f "reverprox"
pkill -f "python3 -m http.server"

# Clean up test files
rm -rf tests/tmp/
rm -f tests/fixtures/mock_responses/large.bin
```

## Test Coverage

### Requirement Coverage Matrix

| Requirement                 | Test Coverage | Test Files              |
| --------------------------- | ------------- | ----------------------- |
| 1.1 - CLI Interface         | ✓             | `cli_tests.rs`          |
| 1.2 - Port Validation       | ✓             | `cli_tests.rs`          |
| 1.3 - Domain Validation     | ✓             | `cli_tests.rs`          |
| 2.1 - QUIC Connection       | ✓             | `client_server_flow.rs` |
| 2.2 - InitializationMessage | ✓             | `client_server_flow.rs` |
| 2.3 - Reconnection          | ✓             | `error_scenarios.rs`    |
| 3.1 - HTTP Forwarding       | ✓             | `client_server_flow.rs` |
| 3.2 - TCP Proxy             | ✓             | `client_server_flow.rs` |
| 3.3 - Response Handling     | ✓             | `client_server_flow.rs` |
| 4.1 - Connection Storage    | ✓             | `subdomain_routing.rs`  |
| 4.2 - Subdomain Conflicts   | ✓             | `subdomain_routing.rs`  |
| 4.3 - Connection Cleanup    | ✓             | `multiple_clients.rs`   |
| 5.1 - HTTP Interface        | ✓             | `subdomain_routing.rs`  |
| 5.2 - Subdomain Extraction  | ✓             | `subdomain_routing.rs`  |
| 5.3 - Request Routing       | ✓             | `subdomain_routing.rs`  |
| 6.1 - Configuration         | ✓             | `local_mode.rs`         |
| 6.2 - TLS Security          | ✓             | `client_server_flow.rs` |
| 7.1 - Error Messages        | ✓             | `error_scenarios.rs`    |
| 7.2 - Status Logging        | ✓             | `error_scenarios.rs`    |
| 8.1 - Resource Usage        | ✓             | Performance tests       |

### Running Coverage Analysis

```bash
# Install coverage tools
cargo install cargo-tarpaulin

# Generate coverage report
cargo tarpaulin --out Html --output-dir coverage/

# View coverage report
open coverage/tarpaulin-report.html
```

This comprehensive testing documentation ensures that all aspects of the reverse proxy terminal utility are thoroughly tested, from basic functionality to edge cases and performance scenarios.
