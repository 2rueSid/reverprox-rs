use log::{info, debug, trace, warn, error};
use std::env;
use uuid::Uuid;

/// Initialize the logging system based on environment variables
/// Note: This function sets up logging configuration but the actual logger
/// initialization should be done by the application using env_logger or similar
pub fn init_logging(component: &str) {
    let log_level = get_log_level();
    let log_format = get_log_format();
    let verbose_mode = is_verbose_mode();
    let trace_requests = is_trace_requests_enabled();
    let log_performance = is_performance_logging_enabled();

    // Log initialization info
    info!("{} logging initialized", component);
    info!("Log level: {:?}", log_level);
    info!("Log format: {:?}", log_format);
    info!("Verbose mode: {}", verbose_mode);
    info!("Trace requests: {}", trace_requests);
    info!("Performance logging: {}", log_performance);
}

#[derive(Debug, Clone)]
pub enum LogFormat {
    Plain,
    Structured,
    Json,
}

/// Get log level from environment variable
fn get_log_level() -> LogLevel {
    match env::var("REVERPROX_LOG_LEVEL").as_deref() {
        Ok("ERROR") => LogLevel::Error,
        Ok("WARN") => LogLevel::Warn,
        Ok("INFO") => LogLevel::Info,
        Ok("DEBUG") => LogLevel::Debug,
        Ok("TRACE") => LogLevel::Trace,
        Ok(level) => {
            eprintln!("Warning: Invalid log level '{}', using INFO", level);
            LogLevel::Info
        }
        Err(_) => LogLevel::Info, // Default level
    }
}

#[derive(Debug, Clone)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

/// Get log format from environment variable
fn get_log_format() -> LogFormat {
    match env::var("REVERPROX_LOG_FORMAT").as_deref() {
        Ok("JSON") => LogFormat::Json,
        Ok("PLAIN") => LogFormat::Plain,
        Ok("STRUCTURED") => LogFormat::Structured,
        Ok(format) => {
            eprintln!("Warning: Invalid log format '{}', using PLAIN", format);
            LogFormat::Plain
        }
        Err(_) => LogFormat::Plain, // Default format
    }
}

/// Check if verbose mode is enabled
pub fn is_verbose_mode() -> bool {
    match env::var("REVERPROX_VERBOSE").as_deref() {
        Ok("true") | Ok("1") | Ok("yes") => true,
        _ => false,
    }
}

/// Check if request tracing is enabled
pub fn is_trace_requests_enabled() -> bool {
    match env::var("REVERPROX_TRACE_REQUESTS").as_deref() {
        Ok("true") | Ok("1") | Ok("yes") => true,
        _ => false,
    }
}

/// Check if performance logging is enabled
pub fn is_performance_logging_enabled() -> bool {
    match env::var("REVERPROX_LOG_PERFORMANCE").as_deref() {
        Ok("true") | Ok("1") | Ok("yes") => true,
        _ => false,
    }
}

/// Log connection events with structured information
pub fn log_connection_event(event: &str, details: &ConnectionEventDetails) {
    if is_verbose_mode() {
        info!(
            "Connection event: {} | connection_id: {} | endpoint: {} | subdomain: {} | local_port: {}",
            event,
            details.connection_id.unwrap_or_default(),
            details.endpoint.as_deref().unwrap_or("unknown"),
            details.subdomain.as_deref().unwrap_or("unknown"),
            details.local_port.unwrap_or(0)
        );
    } else {
        info!("Connection event: {}", event);
    }
}

/// Log client registration events
pub fn log_client_registration(event: &str, details: &ClientRegistrationDetails) {
    if is_verbose_mode() {
        info!(
            "Client registration: {} | connection_id: {} | subdomain: {} | client_addr: {} | proxy_target: {}:{}",
            event,
            details.connection_id.unwrap_or_default(),
            details.subdomain.as_deref().unwrap_or("unknown"),
            details.client_addr.as_deref().unwrap_or("unknown"),
            details.proxy_host.as_deref().unwrap_or("unknown"),
            details.proxy_port.unwrap_or(0)
        );
    } else {
        info!("Client registration: {} | subdomain: {}", event, details.subdomain.as_deref().unwrap_or("unknown"));
    }
}

/// Log HTTP request/response details when tracing is enabled
pub fn log_http_request(request: &HttpRequestDetails) {
    if is_trace_requests_enabled() {
        trace!(
            "HTTP Request | subdomain: {} | method: {} | path: {} | headers: {} | body_size: {} bytes | client_ip: {}",
            request.subdomain.as_deref().unwrap_or("unknown"),
            request.method,
            request.path,
            request.headers_count,
            request.body_size,
            request.client_ip.as_deref().unwrap_or("unknown")
        );
    }
}

/// Log HTTP response details when tracing is enabled
pub fn log_http_response(response: &HttpResponseDetails) {
    if is_trace_requests_enabled() {
        trace!(
            "HTTP Response | subdomain: {} | status: {} | headers: {} | body_size: {} bytes | response_time: {}ms",
            response.subdomain.as_deref().unwrap_or("unknown"),
            response.status,
            response.headers_count,
            response.body_size,
            response.response_time_ms
        );
    }
}

/// Log HTTP routing events
pub fn log_http_routing(event: &str, details: &HttpRoutingDetails) {
    if is_trace_requests_enabled() {
        trace!(
            "HTTP routing: {} | subdomain: {} | method: {} | path: {} | client_ip: {} | response_time: {}ms",
            event,
            details.subdomain.as_deref().unwrap_or("unknown"),
            details.method.as_deref().unwrap_or("unknown"),
            details.path.as_deref().unwrap_or("unknown"),
            details.client_ip.as_deref().unwrap_or("unknown"),
            details.response_time_ms.unwrap_or(0)
        );
    } else if is_verbose_mode() {
        debug!("HTTP routing: {} | subdomain: {}", event, details.subdomain.as_deref().unwrap_or("unknown"));
    }
}

/// Log QUIC connection events
pub fn log_quic_connection(event: &str, details: &QuicConnectionDetails) {
    if is_verbose_mode() {
        info!(
            "QUIC connection: {} | connection_id: {} | remote_addr: {} | stream_count: {}",
            event,
            details.connection_id.unwrap_or_default(),
            details.remote_addr.as_deref().unwrap_or("unknown"),
            details.stream_count.unwrap_or(0)
        );
    } else {
        info!("QUIC connection: {}", event);
    }
}

/// Log performance metrics
pub fn log_performance_metrics(metrics: &PerformanceMetrics) {
    if is_performance_logging_enabled() {
        debug!(
            "Performance metrics | active_connections: {} | total_requests: {} | avg_response_time: {}ms | error_rate: {:.2}% | requests_per_second: {:.1}",
            metrics.active_connections,
            metrics.total_requests,
            metrics.avg_response_time_ms,
            metrics.error_rate_percent,
            metrics.requests_per_second.unwrap_or(0.0)
        );
    }
}

/// Log resource usage metrics
pub fn log_resource_usage(usage: &ResourceUsage) {
    if is_performance_logging_enabled() {
        debug!(
            "Resource usage | memory: {:.1}MB | cpu: {:.1}% | file_descriptors: {} | network_sent: {:.1}MB | network_received: {:.1}MB | active_streams: {}",
            usage.memory_mb,
            usage.cpu_percent,
            usage.open_file_descriptors,
            usage.network_bytes_sent_mb,
            usage.network_bytes_received_mb,
            usage.active_streams.unwrap_or(0)
        );
    }
}

/// Log error with structured information
pub fn log_error_with_context(error: &crate::error::ReverseProxyError, context: &ErrorContext) {
    error!(
        "[{}] {}: {} | Context: {} | Suggestion: {}",
        error.error_code(),
        context.component,
        error,
        context.additional_info.as_deref().unwrap_or("none"),
        error.suggestion()
    );
}

/// Log warning with context
pub fn log_warning_with_context(message: &str, context: &WarningContext) {
    warn!(
        "{} | Component: {} | Context: {}",
        message,
        context.component,
        context.additional_info.as_deref().unwrap_or("none")
    );
}

/// Log reconnection attempt
pub fn log_reconnection_attempt(attempt: u32, max_attempts: u32, delay_secs: u64, reason: &str) {
    if is_verbose_mode() {
        info!(
            "Reconnection attempt {} of {} in {}s | Reason: {}",
            attempt, max_attempts, delay_secs, reason
        );
    } else {
        info!("Reconnection attempt {} of {}", attempt, max_attempts);
    }
}

/// Log successful reconnection
pub fn log_reconnection_success(attempt: u32, public_url: &str) {
    info!(
        "Reconnection successful after {} attempts | Public URL: {}",
        attempt, public_url
    );
}

/// Log final reconnection failure
pub fn log_reconnection_failure(attempts: u32, last_error: &str) {
    error!(
        "Reconnection failed after {} attempts | Last error: {}",
        attempts, last_error
    );
}

/// Log health check events
pub fn log_health_check(event: &str, details: &HealthCheckDetails) {
    if is_verbose_mode() {
        debug!(
            "Health check: {} | connection_id: {} | response_time: {}ms | status: {}",
            event,
            details.connection_id.unwrap_or_default(),
            details.response_time_ms.unwrap_or(0),
            details.status
        );
    }
}

/// Log connection cleanup events
pub fn log_connection_cleanup(event: &str, details: &ConnectionCleanupDetails) {
    if is_verbose_mode() {
        info!(
            "Connection cleanup: {} | connection_id: {} | subdomain: {} | reason: {} | cleanup_time: {}ms",
            event,
            details.connection_id.unwrap_or_default(),
            details.subdomain.as_deref().unwrap_or("unknown"),
            details.reason.as_deref().unwrap_or("unknown"),
            details.cleanup_time_ms.unwrap_or(0)
        );
    } else {
        info!("Connection cleanup: {} | subdomain: {}", event, details.subdomain.as_deref().unwrap_or("unknown"));
    }
}

/// Log shutdown events
pub fn log_shutdown_event(event: &str, details: &ShutdownDetails) {
    info!(
        "Shutdown event: {} | graceful: {} | cleanup_time: {}ms | active_connections: {}",
        event,
        details.graceful,
        details.cleanup_time_ms.unwrap_or(0),
        details.active_connections.unwrap_or(0)
    );
}

/// Log server startup events
pub fn log_server_startup(event: &str, details: &ServerStartupDetails) {
    if is_verbose_mode() {
        info!(
            "Server startup: {} | quic_addr: {} | http_addr: {} | max_connections: {}",
            event,
            details.quic_addr.as_deref().unwrap_or("unknown"),
            details.http_addr.as_deref().unwrap_or("unknown"),
            details.max_connections.unwrap_or(0)
        );
    } else {
        info!("Server startup: {}", event);
    }
}

// Data structures for structured logging

#[derive(Debug, Default)]
pub struct ConnectionEventDetails {
    pub connection_id: Option<Uuid>,
    pub endpoint: Option<String>,
    pub subdomain: Option<String>,
    pub local_port: Option<u16>,
}

#[derive(Debug, Default)]
pub struct ClientRegistrationDetails {
    pub connection_id: Option<Uuid>,
    pub subdomain: Option<String>,
    pub client_addr: Option<String>,
    pub proxy_host: Option<String>,
    pub proxy_port: Option<u16>,
}

#[derive(Debug, Default)]
pub struct HttpRoutingDetails {
    pub subdomain: Option<String>,
    pub method: Option<String>,
    pub path: Option<String>,
    pub client_ip: Option<String>,
    pub response_time_ms: Option<u64>,
}

#[derive(Debug)]
pub struct HttpRequestDetails {
    pub subdomain: Option<String>,
    pub method: String,
    pub path: String,
    pub headers_count: usize,
    pub body_size: usize,
    pub client_ip: Option<String>,
}

#[derive(Debug)]
pub struct HttpResponseDetails {
    pub subdomain: Option<String>,
    pub status: u16,
    pub headers_count: usize,
    pub body_size: usize,
    pub response_time_ms: u64,
}

#[derive(Debug, Default)]
pub struct QuicConnectionDetails {
    pub connection_id: Option<Uuid>,
    pub remote_addr: Option<String>,
    pub stream_count: Option<u32>,
}

#[derive(Debug)]
pub struct PerformanceMetrics {
    pub active_connections: u32,
    pub total_requests: u64,
    pub avg_response_time_ms: u64,
    pub error_rate_percent: f64,
    pub requests_per_second: Option<f64>,
}

#[derive(Debug)]
pub struct ResourceUsage {
    pub memory_mb: f64,
    pub cpu_percent: f64,
    pub open_file_descriptors: u32,
    pub network_bytes_sent_mb: f64,
    pub network_bytes_received_mb: f64,
    pub active_streams: Option<u32>,
}

#[derive(Debug, Default)]
pub struct HealthCheckDetails {
    pub connection_id: Option<Uuid>,
    pub response_time_ms: Option<u64>,
    pub status: String,
}

#[derive(Debug, Default)]
pub struct ConnectionCleanupDetails {
    pub connection_id: Option<Uuid>,
    pub subdomain: Option<String>,
    pub reason: Option<String>,
    pub cleanup_time_ms: Option<u64>,
}

#[derive(Debug, Default)]
pub struct ShutdownDetails {
    pub graceful: bool,
    pub cleanup_time_ms: Option<u64>,
    pub active_connections: Option<u32>,
}

#[derive(Debug, Default)]
pub struct ServerStartupDetails {
    pub quic_addr: Option<String>,
    pub http_addr: Option<String>,
    pub max_connections: Option<usize>,
}

#[derive(Debug)]
pub struct ErrorContext {
    pub component: String,
    pub additional_info: Option<String>,
}

#[derive(Debug)]
pub struct WarningContext {
    pub component: String,
    pub additional_info: Option<String>,
}

/// Convenience macros for logging with context
#[macro_export]
macro_rules! log_error {
    ($error:expr, $component:expr) => {
        $crate::logging::log_error_with_context(
            &$error,
            &$crate::logging::ErrorContext {
                component: $component.to_string(),
                additional_info: None,
            },
        )
    };
    ($error:expr, $component:expr, $context:expr) => {
        $crate::logging::log_error_with_context(
            &$error,
            &$crate::logging::ErrorContext {
                component: $component.to_string(),
                additional_info: Some($context.to_string()),
            },
        )
    };
}

#[macro_export]
macro_rules! log_warning {
    ($message:expr, $component:expr) => {
        $crate::logging::log_warning_with_context(
            $message,
            &$crate::logging::WarningContext {
                component: $component.to_string(),
                additional_info: None,
            },
        )
    };
    ($message:expr, $component:expr, $context:expr) => {
        $crate::logging::log_warning_with_context(
            $message,
            &$crate::logging::WarningContext {
                component: $component.to_string(),
                additional_info: Some($context.to_string()),
            },
        )
    };
}

/// Helper function to format duration for logging
pub fn format_duration(duration: std::time::Duration) -> String {
    let total_secs = duration.as_secs();
    let millis = duration.subsec_millis();
    
    if total_secs > 0 {
        format!("{}.{:03}s", total_secs, millis)
    } else {
        format!("{}ms", duration.as_millis())
    }
}

/// Helper function to format bytes for logging
pub fn format_bytes(bytes: usize) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit_index = 0;
    
    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }
    
    if unit_index == 0 {
        format!("{} {}", bytes, UNITS[unit_index])
    } else {
        format!("{:.1} {}", size, UNITS[unit_index])
    }
}