use thiserror::Error;

/// Comprehensive error types for the reverse proxy system
#[derive(Error, Debug, Clone)]
pub enum ReverseProxyError {
    #[error("Configuration error: {0}")]
    Configuration(#[from] ConfigError),
    
    #[error("Connection error: {0}")]
    Connection(#[from] ConnectionError),
    
    #[error("Proxy error: {0}")]
    Proxy(#[from] ProxyError),
    
    #[error("Network error: {0}")]
    Network(#[from] NetworkError),
    
    #[error("Protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    
    #[error("Registration error: {0}")]
    Registration(#[from] RegistrationError),
    
    #[error("Routing error: {0}")]
    Routing(#[from] RoutingError),
    
    #[error("Resource error: {0}")]
    Resource(#[from] ResourceError),
}

#[derive(Error, Debug, Clone)]
pub enum ConfigError {
    #[error("Missing server URL: REVERPROX_SERVER_URL environment variable is required when not using --local mode")]
    MissingServerUrl,
    
    #[error("Invalid server URL format: {url}. Expected format: 'host:port' (e.g., 'example.com:9003' or '127.0.0.1:9003')")]
    InvalidServerUrl { url: String },
    
    #[error("Certificate file does not exist: {path}")]
    CertificateNotFound { path: String },
    
    #[error("TLS certificate not found: {path}")]
    TlsCertificateNotFound { path: String },
    
    #[error("TLS key not found: {path}")]
    TlsKeyNotFound { path: String },
    
    #[error("Invalid TLS certificate: {reason}")]
    InvalidTlsCertificate { reason: String },
    
    #[error("Invalid port number: {port}. Port must be between 1 and 65535")]
    InvalidPort { port: String },
    
    #[error("Port binding failed: {port}. Port may be in use or insufficient permissions")]
    PortBindingFailed { port: u16 },
    
    #[error("Invalid subdomain format: {subdomain}. {reason}")]
    InvalidSubdomain { subdomain: String, reason: String },
    
    #[error("Invalid environment variable: {var}={value}. {reason}")]
    InvalidEnvironmentVariable { var: String, value: String, reason: String },
    
    #[error("Invalid configuration value: {key}={value}. {reason}")]
    InvalidConfigValue { key: String, value: String, reason: String },
    
    #[error("Missing required configuration: {key}")]
    MissingRequiredConfig { key: String },
}

#[derive(Error, Debug, Clone)]
pub enum ConnectionError {
    #[error("Server unreachable: {endpoint}. Check network connectivity and server status")]
    ServerUnreachable { endpoint: String },
    
    #[error("TLS handshake failed: {reason}. Verify server certificate and TLS configuration")]
    TlsHandshakeFailed { reason: String },
    
    #[error("Connection timeout: Server did not respond within {timeout_secs} seconds")]
    ConnectionTimeout { timeout_secs: u64 },
    
    #[error("Authentication failed: {reason}")]
    AuthenticationFailed { reason: String },
    
    #[error("Subdomain conflict: '{subdomain}' is already in use. Choose a different subdomain")]
    SubdomainConflict { subdomain: String },
    
    #[error("Connection lost: {reason}")]
    ConnectionLost { reason: String },
    
    #[error("Maximum reconnection attempts exceeded: {attempts} attempts failed")]
    MaxReconnectAttemptsExceeded { attempts: u32 },
    
    #[error("QUIC connection error: {reason}")]
    QuicError { reason: String },
    
    #[error("Connection ID mismatch: expected {expected}, got {actual}")]
    ConnectionIdMismatch { expected: String, actual: String },
}

#[derive(Error, Debug, Clone)]
pub enum ProxyError {
    #[error("Local service unreachable: {target}. Ensure local service is running on the specified port")]
    LocalServiceUnreachable { target: String },
    
    #[error("Local service timeout: {target} did not respond within {timeout_secs} seconds")]
    LocalServiceTimeout { target: String, timeout_secs: u64 },
    
    #[error("Invalid HTTP response from local service: {reason}")]
    InvalidHttpResponse { reason: String },
    
    #[error("Request too large: {size} bytes exceeds maximum allowed size of {max_size} bytes")]
    RequestTooLarge { size: usize, max_size: usize },
    
    #[error("QUIC transmission failed: {reason}")]
    QuicTransmissionFailed { reason: String },
    
    #[error("HTTP parsing error: {reason}")]
    HttpParsingError { reason: String },
}

#[derive(Error, Debug, Clone)]
pub enum NetworkError {
    #[error("Network unreachable: {reason}. Check network connectivity and firewall settings")]
    NetworkUnreachable { reason: String },
    
    #[error("DNS resolution failed: {hostname}. Verify hostname and DNS configuration")]
    DnsResolutionFailed { hostname: String },
    
    #[error("Port binding failed: {port}. Port may be in use or insufficient permissions")]
    PortBindingFailed { port: u16 },
    
    #[error("Socket error: {reason}")]
    SocketError { reason: String },
    
    #[error("IO error: {reason}")]
    IoError { reason: String },
    
    #[error("TLS error: {reason}")]
    TlsError { reason: String },
    
    #[error("QUIC error: {reason}")]
    QuicError { reason: String },
}

#[derive(Error, Debug, Clone)]
pub enum ProtocolError {
    #[error("Invalid message format: {reason}")]
    InvalidMessageFormat { reason: String },
    
    #[error("Unexpected message type: expected {expected}, got {actual}")]
    UnexpectedMessageType { expected: String, actual: String },
    
    #[error("Connection ID mismatch: expected {expected}, got {actual}")]
    ConnectionIdMismatch { expected: String, actual: String },
    
    #[error("Connection ID not found: {connection_id}")]
    ConnectionIdNotFound { connection_id: String },
    
    #[error("Message encoding error: {reason}")]
    MessageEncodingError { reason: String },
    
    #[error("Message decoding error: {reason}")]
    MessageDecodingError { reason: String },
    
    #[error("Protocol version mismatch: {reason}")]
    ProtocolVersionMismatch { reason: String },
    
    #[error("Stream error: {reason}")]
    StreamError { reason: String },
}

#[derive(Error, Debug, Clone)]
pub enum RegistrationError {
    #[error("Subdomain already registered: '{subdomain}' is already in use")]
    SubdomainConflict { subdomain: String },
    
    #[error("Invalid subdomain format: '{subdomain}'. {reason}")]
    InvalidSubdomain { subdomain: String, reason: String },
    
    #[error("Connection limit exceeded: maximum {max_connections} connections allowed")]
    ConnectionLimitExceeded { max_connections: usize },
    
    #[error("Invalid client message: {reason}")]
    InvalidClientMessage { reason: String },
    
    #[error("Registration timeout: client did not complete registration within {timeout_secs} seconds")]
    RegistrationTimeout { timeout_secs: u64 },
    
    #[error("Client authentication failed: {reason}")]
    ClientAuthenticationFailed { reason: String },
}

#[derive(Error, Debug, Clone)]
pub enum RoutingError {
    #[error("Subdomain not found: '{subdomain}' is not registered")]
    SubdomainNotFound { subdomain: String },
    
    #[error("Client unavailable: connection to '{subdomain}' is not active")]
    ClientUnavailable { subdomain: String },
    
    #[error("Request timeout: client did not respond within {timeout_secs} seconds")]
    RequestTimeout { timeout_secs: u64 },
    
    #[error("Invalid HTTP request: {reason}")]
    InvalidHttpRequest { reason: String },
    
    #[error("Request too large: {size} bytes exceeds maximum allowed size of {max_size} bytes")]
    RequestTooLarge { size: usize, max_size: usize },
    
    #[error("QUIC transmission failed: {reason}")]
    QuicTransmissionFailed { reason: String },
}

#[derive(Error, Debug, Clone)]
pub enum ResourceError {
    #[error("Memory exhaustion: {reason}")]
    MemoryExhaustion { reason: String },
    
    #[error("File descriptor limit exceeded: {current}/{max}")]
    FileDescriptorLimitExceeded { current: u32, max: u32 },
    
    #[error("Connection pool exhausted: {active_connections} active connections")]
    ConnectionPoolExhausted { active_connections: usize },
    
    #[error("Thread pool exhausted: {reason}")]
    ThreadPoolExhausted { reason: String },
    
    #[error("Disk space exhausted: {reason}")]
    DiskSpaceExhausted { reason: String },
}

impl ReverseProxyError {
    /// Get the error code for programmatic identification
    pub fn error_code(&self) -> &'static str {
        match self {
            ReverseProxyError::Configuration(e) => e.error_code(),
            ReverseProxyError::Connection(e) => e.error_code(),
            ReverseProxyError::Proxy(e) => e.error_code(),
            ReverseProxyError::Network(e) => e.error_code(),
            ReverseProxyError::Protocol(e) => e.error_code(),
            ReverseProxyError::Registration(e) => e.error_code(),
            ReverseProxyError::Routing(e) => e.error_code(),
            ReverseProxyError::Resource(e) => e.error_code(),
        }
    }

    /// Get HTTP status code for HTTP responses (server-side)
    pub fn http_status(&self) -> u16 {
        match self {
            ReverseProxyError::Configuration(_) => 500, // Internal Server Error
            ReverseProxyError::Connection(_) => 502, // Bad Gateway
            ReverseProxyError::Proxy(_) => 502, // Bad Gateway
            ReverseProxyError::Network(_) => 502, // Bad Gateway
            ReverseProxyError::Protocol(_) => 400, // Bad Request
            ReverseProxyError::Registration(e) => e.http_status(),
            ReverseProxyError::Routing(e) => e.http_status(),
            ReverseProxyError::Resource(_) => 503, // Service Unavailable
        }
    }

    /// Get a user-friendly suggestion for resolving the error
    pub fn suggestion(&self) -> &'static str {
        match self {
            ReverseProxyError::Configuration(e) => e.suggestion(),
            ReverseProxyError::Connection(e) => e.suggestion(),
            ReverseProxyError::Proxy(e) => e.suggestion(),
            ReverseProxyError::Network(e) => e.suggestion(),
            ReverseProxyError::Protocol(e) => e.suggestion(),
            ReverseProxyError::Registration(e) => e.suggestion(),
            ReverseProxyError::Routing(e) => e.suggestion(),
            ReverseProxyError::Resource(e) => e.suggestion(),
        }
    }

    /// Check if this error is recoverable through retry
    pub fn is_recoverable(&self) -> bool {
        match self {
            ReverseProxyError::Configuration(_) => false,
            ReverseProxyError::Connection(e) => e.is_recoverable(),
            ReverseProxyError::Proxy(e) => e.is_recoverable(),
            ReverseProxyError::Network(e) => e.is_recoverable(),
            ReverseProxyError::Protocol(e) => e.is_recoverable(),
            ReverseProxyError::Registration(e) => e.is_recoverable(),
            ReverseProxyError::Routing(e) => e.is_recoverable(),
            ReverseProxyError::Resource(e) => e.is_recoverable(),
        }
    }

    /// Get the component that generated this error
    pub fn component(&self) -> &'static str {
        match self {
            ReverseProxyError::Configuration(_) => "CONFIG",
            ReverseProxyError::Connection(_) => "CONNECTION",
            ReverseProxyError::Proxy(_) => "PROXY",
            ReverseProxyError::Network(_) => "NETWORK",
            ReverseProxyError::Protocol(_) => "PROTOCOL",
            ReverseProxyError::Registration(_) => "REGISTRATION",
            ReverseProxyError::Routing(_) => "ROUTING",
            ReverseProxyError::Resource(_) => "RESOURCE",
        }
    }
}

// Implementation for individual error types
impl ConfigError {
    pub fn error_code(&self) -> &'static str {
        match self {
            ConfigError::MissingServerUrl => "CONF_001",
            ConfigError::InvalidServerUrl { .. } => "CONF_002",
            ConfigError::CertificateNotFound { .. } => "CONF_003",
            ConfigError::TlsCertificateNotFound { .. } => "CONF_004",
            ConfigError::TlsKeyNotFound { .. } => "CONF_005",
            ConfigError::InvalidTlsCertificate { .. } => "CONF_006",
            ConfigError::InvalidPort { .. } => "CONF_007",
            ConfigError::PortBindingFailed { .. } => "CONF_008",
            ConfigError::InvalidSubdomain { .. } => "CONF_009",
            ConfigError::InvalidEnvironmentVariable { .. } => "CONF_010",
            ConfigError::InvalidConfigValue { .. } => "CONF_011",
            ConfigError::MissingRequiredConfig { .. } => "CONF_012",
        }
    }

    pub fn suggestion(&self) -> &'static str {
        match self {
            ConfigError::MissingServerUrl => "Set REVERPROX_SERVER_URL environment variable or use --local flag",
            ConfigError::InvalidServerUrl { .. } => "Check server URL format and ensure server is accessible",
            ConfigError::CertificateNotFound { .. } => "Verify certificate file path and permissions",
            ConfigError::TlsCertificateNotFound { .. } => "Verify TLS certificate file path and permissions",
            ConfigError::TlsKeyNotFound { .. } => "Verify TLS key file path and permissions",
            ConfigError::InvalidTlsCertificate { .. } => "Check TLS certificate format and validity",
            ConfigError::InvalidPort { .. } => "Use a valid port number between 1 and 65535",
            ConfigError::PortBindingFailed { .. } => "Use a different port or check port availability",
            ConfigError::InvalidSubdomain { .. } => "Use a valid subdomain following DNS naming conventions",
            ConfigError::InvalidEnvironmentVariable { .. } => "Check environment variable format and value",
            ConfigError::InvalidConfigValue { .. } => "Check configuration value format and range",
            ConfigError::MissingRequiredConfig { .. } => "Provide required configuration parameter",
        }
    }
}

impl ConnectionError {
    pub fn error_code(&self) -> &'static str {
        match self {
            ConnectionError::ServerUnreachable { .. } => "CONN_001",
            ConnectionError::TlsHandshakeFailed { .. } => "CONN_002",
            ConnectionError::ConnectionTimeout { .. } => "CONN_003",
            ConnectionError::AuthenticationFailed { .. } => "CONN_004",
            ConnectionError::SubdomainConflict { .. } => "CONN_005",
            ConnectionError::ConnectionLost { .. } => "CONN_006",
            ConnectionError::MaxReconnectAttemptsExceeded { .. } => "CONN_007",
            ConnectionError::QuicError { .. } => "CONN_008",
            ConnectionError::ConnectionIdMismatch { .. } => "CONN_009",
        }
    }

    pub fn suggestion(&self) -> &'static str {
        match self {
            ConnectionError::ServerUnreachable { .. } => "Check network connectivity and server status",
            ConnectionError::TlsHandshakeFailed { .. } => "Verify server certificate and TLS configuration",
            ConnectionError::ConnectionTimeout { .. } => "Check network latency and server responsiveness",
            ConnectionError::AuthenticationFailed { .. } => "Verify credentials and server configuration",
            ConnectionError::SubdomainConflict { .. } => "Choose a different subdomain name",
            ConnectionError::ConnectionLost { .. } => "Check network stability and server availability",
            ConnectionError::MaxReconnectAttemptsExceeded { .. } => "Check server availability and network connectivity",
            ConnectionError::QuicError { .. } => "Check QUIC protocol compatibility and network configuration",
            ConnectionError::ConnectionIdMismatch { .. } => "Check connection state and message routing",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            ConnectionError::ServerUnreachable { .. } => true,
            ConnectionError::TlsHandshakeFailed { .. } => false,
            ConnectionError::ConnectionTimeout { .. } => true,
            ConnectionError::AuthenticationFailed { .. } => false,
            ConnectionError::SubdomainConflict { .. } => false,
            ConnectionError::ConnectionLost { .. } => true,
            ConnectionError::MaxReconnectAttemptsExceeded { .. } => false,
            ConnectionError::QuicError { .. } => true,
            ConnectionError::ConnectionIdMismatch { .. } => false,
        }
    }
}

impl ProxyError {
    pub fn error_code(&self) -> &'static str {
        match self {
            ProxyError::LocalServiceUnreachable { .. } => "PRXY_001",
            ProxyError::LocalServiceTimeout { .. } => "PRXY_002",
            ProxyError::InvalidHttpResponse { .. } => "PRXY_003",
            ProxyError::RequestTooLarge { .. } => "PRXY_004",
            ProxyError::QuicTransmissionFailed { .. } => "PRXY_005",
            ProxyError::HttpParsingError { .. } => "PRXY_006",
        }
    }

    pub fn suggestion(&self) -> &'static str {
        match self {
            ProxyError::LocalServiceUnreachable { .. } => "Ensure local service is running on the specified port",
            ProxyError::LocalServiceTimeout { .. } => "Check local service responsiveness and performance",
            ProxyError::InvalidHttpResponse { .. } => "Verify local service HTTP compliance",
            ProxyError::RequestTooLarge { .. } => "Reduce request size or increase server limits",
            ProxyError::QuicTransmissionFailed { .. } => "Check network connectivity and QUIC configuration",
            ProxyError::HttpParsingError { .. } => "Verify HTTP request/response format",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            ProxyError::LocalServiceUnreachable { .. } => true,
            ProxyError::LocalServiceTimeout { .. } => true,
            ProxyError::InvalidHttpResponse { .. } => false,
            ProxyError::RequestTooLarge { .. } => false,
            ProxyError::QuicTransmissionFailed { .. } => true,
            ProxyError::HttpParsingError { .. } => false,
        }
    }
}

impl NetworkError {
    pub fn error_code(&self) -> &'static str {
        match self {
            NetworkError::NetworkUnreachable { .. } => "NET_001",
            NetworkError::DnsResolutionFailed { .. } => "NET_002",
            NetworkError::PortBindingFailed { .. } => "NET_003",
            NetworkError::SocketError { .. } => "NET_004",
            NetworkError::IoError { .. } => "NET_005",
            NetworkError::TlsError { .. } => "NET_006",
            NetworkError::QuicError { .. } => "NET_007",
        }
    }

    pub fn suggestion(&self) -> &'static str {
        match self {
            NetworkError::NetworkUnreachable { .. } => "Check network connectivity and firewall settings",
            NetworkError::DnsResolutionFailed { .. } => "Verify hostname and DNS configuration",
            NetworkError::PortBindingFailed { .. } => "Use a different port or check port availability",
            NetworkError::SocketError { .. } => "Check network configuration and permissions",
            NetworkError::IoError { .. } => "Check file permissions and system resources",
            NetworkError::TlsError { .. } => "Check TLS configuration and certificates",
            NetworkError::QuicError { .. } => "Check QUIC configuration and network compatibility",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            NetworkError::NetworkUnreachable { .. } => true,
            NetworkError::DnsResolutionFailed { .. } => true,
            NetworkError::PortBindingFailed { .. } => false,
            NetworkError::SocketError { .. } => true,
            NetworkError::IoError { .. } => true,
            NetworkError::TlsError { .. } => false,
            NetworkError::QuicError { .. } => true,
        }
    }
}

impl ProtocolError {
    pub fn error_code(&self) -> &'static str {
        match self {
            ProtocolError::InvalidMessageFormat { .. } => "PROT_001",
            ProtocolError::UnexpectedMessageType { .. } => "PROT_002",
            ProtocolError::ConnectionIdMismatch { .. } => "PROT_003",
            ProtocolError::ConnectionIdNotFound { .. } => "PROT_004",
            ProtocolError::MessageEncodingError { .. } => "PROT_005",
            ProtocolError::MessageDecodingError { .. } => "PROT_006",
            ProtocolError::ProtocolVersionMismatch { .. } => "PROT_007",
            ProtocolError::StreamError { .. } => "PROT_008",
        }
    }

    pub fn suggestion(&self) -> &'static str {
        match self {
            ProtocolError::InvalidMessageFormat { .. } => "Check message format and protocol compatibility",
            ProtocolError::UnexpectedMessageType { .. } => "Verify protocol state and message sequence",
            ProtocolError::ConnectionIdMismatch { .. } => "Check connection state and message routing",
            ProtocolError::ConnectionIdNotFound { .. } => "Check connection registration and cleanup",
            ProtocolError::MessageEncodingError { .. } => "Verify message content and encoding",
            ProtocolError::MessageDecodingError { .. } => "Check message integrity and protocol version",
            ProtocolError::ProtocolVersionMismatch { .. } => "Ensure client and server protocol compatibility",
            ProtocolError::StreamError { .. } => "Check QUIC stream state and network connectivity",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            ProtocolError::InvalidMessageFormat { .. } => false,
            ProtocolError::UnexpectedMessageType { .. } => false,
            ProtocolError::ConnectionIdMismatch { .. } => false,
            ProtocolError::ConnectionIdNotFound { .. } => false,
            ProtocolError::MessageEncodingError { .. } => false,
            ProtocolError::MessageDecodingError { .. } => false,
            ProtocolError::ProtocolVersionMismatch { .. } => false,
            ProtocolError::StreamError { .. } => true,
        }
    }
}

impl RegistrationError {
    pub fn error_code(&self) -> &'static str {
        match self {
            RegistrationError::SubdomainConflict { .. } => "REG_001",
            RegistrationError::InvalidSubdomain { .. } => "REG_002",
            RegistrationError::ConnectionLimitExceeded { .. } => "REG_003",
            RegistrationError::InvalidClientMessage { .. } => "REG_004",
            RegistrationError::RegistrationTimeout { .. } => "REG_005",
            RegistrationError::ClientAuthenticationFailed { .. } => "REG_006",
        }
    }

    pub fn http_status(&self) -> u16 {
        match self {
            RegistrationError::SubdomainConflict { .. } => 409, // Conflict
            RegistrationError::InvalidSubdomain { .. } => 400, // Bad Request
            RegistrationError::ConnectionLimitExceeded { .. } => 503, // Service Unavailable
            RegistrationError::InvalidClientMessage { .. } => 400, // Bad Request
            RegistrationError::RegistrationTimeout { .. } => 408, // Request Timeout
            RegistrationError::ClientAuthenticationFailed { .. } => 401, // Unauthorized
        }
    }

    pub fn suggestion(&self) -> &'static str {
        match self {
            RegistrationError::SubdomainConflict { .. } => "Choose a different subdomain name",
            RegistrationError::InvalidSubdomain { .. } => "Use a valid subdomain following DNS naming conventions",
            RegistrationError::ConnectionLimitExceeded { .. } => "Wait for connections to be freed or contact administrator",
            RegistrationError::InvalidClientMessage { .. } => "Check client message format and protocol version",
            RegistrationError::RegistrationTimeout { .. } => "Check network connectivity and client responsiveness",
            RegistrationError::ClientAuthenticationFailed { .. } => "Verify client credentials and authentication method",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            RegistrationError::SubdomainConflict { .. } => false,
            RegistrationError::InvalidSubdomain { .. } => false,
            RegistrationError::ConnectionLimitExceeded { .. } => true,
            RegistrationError::InvalidClientMessage { .. } => false,
            RegistrationError::RegistrationTimeout { .. } => true,
            RegistrationError::ClientAuthenticationFailed { .. } => false,
        }
    }
}

impl RoutingError {
    pub fn error_code(&self) -> &'static str {
        match self {
            RoutingError::SubdomainNotFound { .. } => "ROUT_001",
            RoutingError::ClientUnavailable { .. } => "ROUT_002",
            RoutingError::RequestTimeout { .. } => "ROUT_003",
            RoutingError::InvalidHttpRequest { .. } => "ROUT_004",
            RoutingError::RequestTooLarge { .. } => "ROUT_005",
            RoutingError::QuicTransmissionFailed { .. } => "ROUT_006",
        }
    }

    pub fn http_status(&self) -> u16 {
        match self {
            RoutingError::SubdomainNotFound { .. } => 404, // Not Found
            RoutingError::ClientUnavailable { .. } => 503, // Service Unavailable
            RoutingError::RequestTimeout { .. } => 504, // Gateway Timeout
            RoutingError::InvalidHttpRequest { .. } => 400, // Bad Request
            RoutingError::RequestTooLarge { .. } => 413, // Payload Too Large
            RoutingError::QuicTransmissionFailed { .. } => 502, // Bad Gateway
        }
    }

    pub fn suggestion(&self) -> &'static str {
        match self {
            RoutingError::SubdomainNotFound { .. } => "Verify subdomain is registered and active",
            RoutingError::ClientUnavailable { .. } => "Check client connection status and availability",
            RoutingError::RequestTimeout { .. } => "Check client responsiveness and network connectivity",
            RoutingError::InvalidHttpRequest { .. } => "Verify HTTP request format and headers",
            RoutingError::RequestTooLarge { .. } => "Reduce request size or increase server limits",
            RoutingError::QuicTransmissionFailed { .. } => "Check QUIC connection and network stability",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            RoutingError::SubdomainNotFound { .. } => false,
            RoutingError::ClientUnavailable { .. } => true,
            RoutingError::RequestTimeout { .. } => true,
            RoutingError::InvalidHttpRequest { .. } => false,
            RoutingError::RequestTooLarge { .. } => false,
            RoutingError::QuicTransmissionFailed { .. } => true,
        }
    }
}

impl ResourceError {
    pub fn error_code(&self) -> &'static str {
        match self {
            ResourceError::MemoryExhaustion { .. } => "RES_001",
            ResourceError::FileDescriptorLimitExceeded { .. } => "RES_002",
            ResourceError::ConnectionPoolExhausted { .. } => "RES_003",
            ResourceError::ThreadPoolExhausted { .. } => "RES_004",
            ResourceError::DiskSpaceExhausted { .. } => "RES_005",
        }
    }

    pub fn suggestion(&self) -> &'static str {
        match self {
            ResourceError::MemoryExhaustion { .. } => "Increase available memory or reduce memory usage",
            ResourceError::FileDescriptorLimitExceeded { .. } => "Increase file descriptor limits or close unused connections",
            ResourceError::ConnectionPoolExhausted { .. } => "Wait for connections to be freed or increase pool size",
            ResourceError::ThreadPoolExhausted { .. } => "Increase thread pool size or reduce concurrent operations",
            ResourceError::DiskSpaceExhausted { .. } => "Free disk space or increase storage capacity",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            ResourceError::MemoryExhaustion { .. } => true,
            ResourceError::FileDescriptorLimitExceeded { .. } => true,
            ResourceError::ConnectionPoolExhausted { .. } => true,
            ResourceError::ThreadPoolExhausted { .. } => true,
            ResourceError::DiskSpaceExhausted { .. } => false,
        }
    }
}

// Standard error conversions
impl From<std::io::Error> for ReverseProxyError {
    fn from(err: std::io::Error) -> Self {
        ReverseProxyError::Network(NetworkError::IoError {
            reason: err.to_string(),
        })
    }
}

impl From<std::net::AddrParseError> for ReverseProxyError {
    fn from(err: std::net::AddrParseError) -> Self {
        ReverseProxyError::Configuration(ConfigError::InvalidServerUrl {
            url: err.to_string(),
        })
    }
}

/// Helper trait for converting standard errors to our error types
pub trait IntoReverseProxyError<T> {
    fn into_reverse_proxy_error(self) -> Result<T, ReverseProxyError>;
}

impl<T, E> IntoReverseProxyError<T> for Result<T, E>
where
    E: Into<ReverseProxyError>,
{
    fn into_reverse_proxy_error(self) -> Result<T, ReverseProxyError> {
        self.map_err(|e| e.into())
    }
}

/// Type alias for Results using ReverseProxyError
pub type ReverseProxyResult<T> = Result<T, ReverseProxyError>;