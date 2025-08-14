use std::time::Duration;
use tokio::time::{sleep, timeout};

mod common;
mod fixtures;

use common::*;
use fixtures::*;

/// Test basic HTTP server fixture functionality
#[tokio::test]
async fn test_basic_http_get() {
    // Start test HTTP service
    let test_server = TestHttpServer::start(8001, "Hello from test service").await;
    
    // Wait for server to be ready
    sleep(Duration::from_millis(100)).await;
    
    // Test direct connection to test server
    let client = reqwest::Client::new();
    let response = client
        .get("http://127.0.0.1:8001/")
        .send()
        .await
        .expect("Failed to send request to test server");
    
    assert_eq!(response.status(), 200);
    let body = response.text().await.expect("Failed to read response body");
    assert_eq!(body, "Hello from test service");
    
    // Cleanup
    test_server.stop().await;
}

/// Test that server binary can be started
#[tokio::test]
async fn test_server_startup() {
    let test_env = TestEnvironment::new().await;
    
    // Start server
    let mut server_process = test_env.start_server().await;
    
    // Wait a bit for server to start
    sleep(Duration::from_millis(1000)).await;
    
    // Check if server is still running (hasn't crashed)
    match server_process.try_wait() {
        Ok(Some(status)) => {
            panic!("Server exited unexpectedly with status: {}", status);
        }
        Ok(None) => {
            // Server is still running, which is good
        }
        Err(e) => {
            panic!("Error checking server status: {}", e);
        }
    }
    
    // Cleanup
    test_env.cleanup(vec![server_process]).await;
}

/// Test echo server functionality
#[tokio::test]
async fn test_echo_server() {
    let test_server = EchoHttpServer::start(8003).await;
    
    // Wait for server to be ready
    sleep(Duration::from_millis(100)).await;
    
    // Test POST request with body
    let client = reqwest::Client::new();
    let response = client
        .post("http://127.0.0.1:8003/echo")
        .header("Content-Type", "application/json")
        .body(r#"{"message": "test data"}"#)
        .send()
        .await
        .expect("Failed to send request to echo server");
    
    assert_eq!(response.status(), 200);
    let body = response.text().await.expect("Failed to read response body");
    assert!(body.contains("test data"));
    
    test_server.stop().await;
}

/// Test header echo server functionality
#[tokio::test]
async fn test_header_echo_server() {
    let test_server = HeaderEchoServer::start(8004).await;
    
    // Wait for server to be ready
    sleep(Duration::from_millis(100)).await;
    
    // Test request with custom headers
    let client = reqwest::Client::new();
    let response = client
        .get("http://127.0.0.1:8004/headers")
        .header("X-Custom-Header", "custom-value")
        .header("Authorization", "Bearer token123")
        .send()
        .await
        .expect("Failed to send request to header echo server");
    
    assert_eq!(response.status(), 200);
    let body = response.text().await.expect("Failed to read response body");
    
    // Debug: print the actual response body
    println!("Response body: {}", body);
    
    // Check for headers (case-insensitive)
    let body_lower = body.to_lowercase();
    assert!(body_lower.contains("x-custom-header") && body_lower.contains("custom-value"), 
            "Response should contain X-Custom-Header: custom-value, got: {}", body);
    assert!(body_lower.contains("authorization") && body_lower.contains("bearer token123"), 
            "Response should contain Authorization: Bearer token123, got: {}", body);
    
    test_server.stop().await;
}

/// Test that client binary can be started with valid arguments
#[tokio::test]
async fn test_client_startup() {
    let test_env = TestEnvironment::new().await;
    
    // Start a test HTTP service first
    let test_server = TestHttpServer::start(8005, "Test service").await;
    sleep(Duration::from_millis(100)).await;
    
    // Start client (it will try to connect to server, but that's ok for this test)
    let mut client_process = test_env.start_client(8005, "testclient").await;
    
    // Wait a bit for client to start
    sleep(Duration::from_millis(2000)).await;
    
    // Check if client is still running or exited gracefully
    match client_process.try_wait() {
        Ok(Some(status)) => {
            // Client exited, which is expected if server isn't running
            println!("Client exited with status: {}", status);
        }
        Ok(None) => {
            // Client is still running, which is also fine
            println!("Client is still running");
        }
        Err(e) => {
            panic!("Error checking client status: {}", e);
        }
    }
    
    // Cleanup
    test_env.cleanup(vec![client_process]).await;
    test_server.stop().await;
}

/// Test large payload handling with test server
#[tokio::test]
async fn test_large_payload_test_server() {
    // Create a large response (100KB to keep test fast)
    let large_response = "x".repeat(100 * 1024);
    let test_server = TestHttpServer::start(8015, &large_response).await;
    
    // Wait for server to be ready
    sleep(Duration::from_millis(100)).await;
    
    // Test large payload transfer directly to test server
    let client = reqwest::Client::new();
    let response = timeout(
        Duration::from_secs(5),
        client.get("http://127.0.0.1:8015/").send()
    ).await.expect("Request should complete within timeout")
    .expect("Request should succeed");
    
    assert_eq!(response.status(), 200);
    let body = response.text().await.expect("Should read response body");
    assert_eq!(body.len(), 100 * 1024);
    assert!(body.chars().all(|c| c == 'x'));
    
    test_server.stop().await;
}