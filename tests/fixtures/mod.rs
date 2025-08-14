use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

pub struct TestHttpServer {
    handle: JoinHandle<()>,
    shutdown_tx: tokio::sync::oneshot::Sender<()>,
}

impl TestHttpServer {
    pub async fn start(port: u16, response_body: &str) -> Self {
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::oneshot::channel();
        let response_body = response_body.to_string();
        
        let handle = tokio::spawn(async move {
            let listener = TcpListener::bind(format!("127.0.0.1:{}", port))
                .await
                .expect("Failed to bind test server");

            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        break;
                    }
                    result = listener.accept() => {
                        match result {
                            Ok((stream, _)) => {
                                let response_body = response_body.clone();
                                tokio::spawn(async move {
                                    handle_test_request(stream, response_body).await;
                                });
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        });

        Self { handle, shutdown_tx }
    }

    pub async fn stop(self) {
        let _ = self.shutdown_tx.send(());
        let _ = self.handle.await;
    }
}

pub struct EchoHttpServer {
    handle: JoinHandle<()>,
    shutdown_tx: tokio::sync::oneshot::Sender<()>,
}

impl EchoHttpServer {
    pub async fn start(port: u16) -> Self {
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::oneshot::channel();
        
        let handle = tokio::spawn(async move {
            let listener = TcpListener::bind(format!("127.0.0.1:{}", port))
                .await
                .expect("Failed to bind echo server");

            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        break;
                    }
                    result = listener.accept() => {
                        match result {
                            Ok((stream, _)) => {
                                tokio::spawn(async move {
                                    handle_echo_request(stream).await;
                                });
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        });

        Self { handle, shutdown_tx }
    }

    pub async fn stop(self) {
        let _ = self.shutdown_tx.send(());
        let _ = self.handle.await;
    }
}

pub struct HeaderEchoServer {
    handle: JoinHandle<()>,
    shutdown_tx: tokio::sync::oneshot::Sender<()>,
}

impl HeaderEchoServer {
    pub async fn start(port: u16) -> Self {
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::oneshot::channel();
        
        let handle = tokio::spawn(async move {
            let listener = TcpListener::bind(format!("127.0.0.1:{}", port))
                .await
                .expect("Failed to bind header echo server");

            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        break;
                    }
                    result = listener.accept() => {
                        match result {
                            Ok((stream, _)) => {
                                tokio::spawn(async move {
                                    handle_header_echo_request(stream).await;
                                });
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        });

        Self { handle, shutdown_tx }
    }

    pub async fn stop(self) {
        let _ = self.shutdown_tx.send(());
        let _ = self.handle.await;
    }
}

async fn handle_test_request(mut stream: TcpStream, response_body: String) {
    let mut buffer = vec![0; 4096];
    
    // Read the request
    match stream.read(&mut buffer).await {
        Ok(_) => {
            // Send HTTP response
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: text/plain\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            
            let _ = stream.write_all(response.as_bytes()).await;
        }
        Err(_) => {}
    }
}

async fn handle_echo_request(mut stream: TcpStream) {
    let mut buffer = vec![0; 4096];
    
    match stream.read(&mut buffer).await {
        Ok(n) => {
            let request = String::from_utf8_lossy(&buffer[..n]);
            
            // Extract body from HTTP request
            let body = if let Some(body_start) = request.find("\r\n\r\n") {
                request[body_start + 4..].trim_end_matches('\0').to_string()
            } else {
                "No body".to_string()
            };
            
            let response_body = format!("Echo: {}", body);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: text/plain\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            
            let _ = stream.write_all(response.as_bytes()).await;
        }
        Err(_) => {}
    }
}

async fn handle_header_echo_request(mut stream: TcpStream) {
    let mut buffer = vec![0; 4096];
    
    match stream.read(&mut buffer).await {
        Ok(n) => {
            let request = String::from_utf8_lossy(&buffer[..n]);
            
            // Extract headers from HTTP request
            let mut headers = Vec::new();
            for line in request.lines() {
                if line.contains(": ") && !line.starts_with("Host:") && !line.starts_with("User-Agent:") && !line.starts_with("Accept") {
                    headers.push(line.to_string());
                }
            }
            
            let response_body = format!("Headers received:\n{}", headers.join("\n"));
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: text/plain\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            
            let _ = stream.write_all(response.as_bytes()).await;
        }
        Err(_) => {}
    }
}