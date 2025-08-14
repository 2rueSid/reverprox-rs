use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tokio::time::sleep;

pub struct TestEnvironment {
    pub server_port: u16,
    pub http_port: u16,
}

pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    pub headers: HashMap<String, String>,
}

impl TestEnvironment {
    pub async fn new() -> Self {
        Self {
            server_port: 9003,
            http_port: 8080,
        }
    }

    pub async fn start_server(&self) -> Child {
        let mut cmd = Command::new("cargo");
        cmd.args(&["run", "--package", "server"])
            .env("RUST_LOG", "debug")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        cmd.spawn().expect("Failed to start server")
    }

    pub async fn start_client(&self, local_port: u16, subdomain: &str) -> Child {
        let mut cmd = Command::new("cargo");
        cmd.args(&["run", "--package", "reverprox", "--", &local_port.to_string(), subdomain, "--local"])
            .env("RUST_LOG", "debug")
            .env("REVERPROX_SERVER_URL", &format!("127.0.0.1:{}", self.server_port))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        cmd.spawn().expect("Failed to start client")
    }

    pub async fn start_client_local_mode(&self, local_port: u16, subdomain: &str) -> Child {
        let mut cmd = Command::new("cargo");
        cmd.args(&["run", "--package", "reverprox", "--", &local_port.to_string(), subdomain, "--local"])
            .env("RUST_LOG", "debug")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        cmd.spawn().expect("Failed to start client in local mode")
    }

    pub async fn start_client_with_reconnect(&self, local_port: u16, subdomain: &str, attempts: u32, delay: u32) -> Child {
        let mut cmd = Command::new("cargo");
        cmd.args(&["run", "--package", "reverprox", "--", &local_port.to_string(), subdomain, "--local"])
            .env("RUST_LOG", "debug")
            .env("REVERPROX_SERVER_URL", &format!("127.0.0.1:{}", self.server_port))
            .env("REVERPROX_RECONNECT_ATTEMPTS", &attempts.to_string())
            .env("REVERPROX_RECONNECT_DELAY", &delay.to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        cmd.spawn().expect("Failed to start client with reconnect settings")
    }

    pub async fn try_start_client(&self, local_port: u16, subdomain: &str) -> Result<Child, std::io::Error> {
        let mut cmd = Command::new("cargo");
        cmd.args(&["run", "--package", "reverprox", "--", &local_port.to_string(), subdomain, "--local"])
            .env("RUST_LOG", "debug")
            .env("REVERPROX_SERVER_URL", &format!("127.0.0.1:{}", self.server_port))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // Wait a bit and check if the process exits with error
        let mut child = cmd.spawn()?;
        sleep(Duration::from_millis(2000)).await;
        
        match child.try_wait() {
            Ok(Some(status)) if !status.success() => {
                Err(std::io::Error::new(std::io::ErrorKind::Other, "Client failed to start"))
            }
            _ => Ok(child)
        }
    }

    pub async fn send_http_request(&self, subdomain: &str, path: &str, method: &str, body: Option<&str>) -> HttpResponse {
        self.send_http_request_with_headers(subdomain, path, method, body, HashMap::new()).await
    }

    pub async fn send_http_request_with_headers(
        &self, 
        subdomain: &str, 
        path: &str, 
        method: &str, 
        body: Option<&str>,
        headers: HashMap<String, String>
    ) -> HttpResponse {
        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{}{}", self.http_port, path);
        
        let mut request = match method {
            "GET" => client.get(&url),
            "POST" => client.post(&url),
            "PUT" => client.put(&url),
            "DELETE" => client.delete(&url),
            _ => client.get(&url),
        };

        // Add Host header for subdomain routing
        request = request.header("Host", format!("{}.localhost", subdomain));

        // Add custom headers
        for (key, value) in headers {
            request = request.header(&key, &value);
        }

        // Add body if provided
        if let Some(body_content) = body {
            request = request.body(body_content.to_string());
            request = request.header("Content-Type", "application/json");
        }

        let response = request.send().await.expect("Failed to send HTTP request");
        
        let status = response.status().as_u16();
        let response_headers: HashMap<String, String> = response
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
            .collect();
        
        let body = response.text().await.expect("Failed to read response body");

        HttpResponse {
            status,
            body,
            headers: response_headers,
        }
    }

    pub async fn stop_process(&self, mut process: Child) {
        let _ = process.kill();
        let _ = process.wait();
    }

    pub async fn cleanup(&self, processes: Vec<Child>) {
        for mut process in processes {
            let _ = process.kill();
            let _ = process.wait();
        }
        
        // Give some time for cleanup
        sleep(Duration::from_millis(500)).await;
    }
}