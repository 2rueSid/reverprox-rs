use std::time::{Duration, Instant};
use tokio::time::sleep;

mod fixtures;

use fixtures::*;

/// Basic performance test - measure request latency to test server
#[tokio::test]
async fn test_request_latency() {
    let test_server = TestHttpServer::start(8100, "Performance test response").await;
    
    // Wait for server to be ready
    sleep(Duration::from_millis(100)).await;
    
    // Measure latency for multiple requests
    let mut latencies = Vec::new();
    let client = reqwest::Client::new();
    
    for _ in 0..10 {
        let start = Instant::now();
        let response = client
            .get("http://127.0.0.1:8100/")
            .send()
            .await
            .expect("Request should succeed");
        let latency = start.elapsed();
        
        assert_eq!(response.status(), 200);
        latencies.push(latency);
        
        sleep(Duration::from_millis(10)).await;
    }
    
    let avg_latency = latencies.iter().sum::<Duration>() / latencies.len() as u32;
    let max_latency = latencies.iter().max().unwrap();
    let min_latency = latencies.iter().min().unwrap();
    
    println!("Performance Results:");
    println!("  Average latency: {:?}", avg_latency);
    println!("  Min latency: {:?}", min_latency);
    println!("  Max latency: {:?}", max_latency);
    
    // Basic performance assertions (adjust based on expected performance)
    assert!(avg_latency < Duration::from_millis(50), "Average latency should be under 50ms for direct connection");
    assert!(*max_latency < Duration::from_millis(200), "Max latency should be under 200ms for direct connection");
    
    test_server.stop().await;
}

/// Test concurrent request handling to test server
#[tokio::test]
async fn test_concurrent_requests() {
    let test_server = TestHttpServer::start(8101, "Concurrent test response").await;
    
    // Wait for server to be ready
    sleep(Duration::from_millis(100)).await;
    
    // Send multiple concurrent requests
    let start = Instant::now();
    let mut handles = Vec::new();
    
    for i in 0..5 {
        let handle = tokio::spawn(async move {
            let client = reqwest::Client::new();
            let response = client
                .get(&format!("http://127.0.0.1:8101/request{}", i))
                .send()
                .await
                .expect("Request should succeed");
            (i, response)
        });
        handles.push(handle);
    }
    
    // Wait for all requests to complete
    let mut results = Vec::new();
    for handle in handles {
        let (id, response) = handle.await.expect("Request should complete");
        results.push((id, response));
    }
    
    let total_time = start.elapsed();
    
    // Verify all requests succeeded
    for (id, response) in results {
        assert_eq!(response.status(), 200, "Request {} should succeed", id);
        let body = response.text().await.expect("Should read response body");
        assert_eq!(body, "Concurrent test response");
    }
    
    println!("Concurrent test completed in {:?}", total_time);
    assert!(total_time < Duration::from_secs(2), "Concurrent requests should complete within 2 seconds");
    
    test_server.stop().await;
}

/// Test throughput with rapid sequential requests to test server
#[tokio::test]
async fn test_throughput() {
    let test_server = TestHttpServer::start(8102, "Throughput test").await;
    
    // Wait for server to be ready
    sleep(Duration::from_millis(100)).await;
    
    // Send rapid sequential requests
    let num_requests = 20;
    let start = Instant::now();
    let client = reqwest::Client::new();
    
    for i in 0..num_requests {
        let response = client
            .get(&format!("http://127.0.0.1:8102/req{}", i))
            .send()
            .await
            .expect("Request should succeed");
        assert_eq!(response.status(), 200);
    }
    
    let total_time = start.elapsed();
    let requests_per_second = num_requests as f64 / total_time.as_secs_f64();
    
    println!("Throughput test results:");
    println!("  {} requests in {:?}", num_requests, total_time);
    println!("  {:.2} requests per second", requests_per_second);
    
    // Basic throughput assertion (adjust based on expected performance)
    assert!(requests_per_second > 50.0, "Should handle at least 50 requests per second for direct connection");
    
    test_server.stop().await;
}