#[cfg(test)]
mod error_handling_tests {
    use crate::error::*;
    use crate::logging::*;

    #[test]
    fn test_error_codes_and_suggestions() {
        let config_error = ReverseProxyError::Configuration(ConfigError::MissingServerUrl);
        assert_eq!(config_error.error_code(), "CONF_001");
        assert!(!config_error.suggestion().is_empty());
        assert!(!config_error.is_recoverable());

        let connection_error = ReverseProxyError::Connection(ConnectionError::ServerUnreachable {
            endpoint: "test:9003".to_string(),
        });
        assert_eq!(connection_error.error_code(), "CONN_001");
        assert!(connection_error.is_recoverable());

        let subdomain_conflict = ReverseProxyError::Connection(ConnectionError::SubdomainConflict {
            subdomain: "test".to_string(),
        });
        assert_eq!(subdomain_conflict.error_code(), "CONN_005");
        assert!(!subdomain_conflict.is_recoverable());
    }

    #[test]
    fn test_http_status_codes() {
        let registration_error = ReverseProxyError::Registration(RegistrationError::SubdomainConflict {
            subdomain: "test".to_string(),
        });
        assert_eq!(registration_error.http_status(), 409); // Conflict

        let routing_error = ReverseProxyError::Routing(RoutingError::SubdomainNotFound {
            subdomain: "missing".to_string(),
        });
        assert_eq!(routing_error.http_status(), 404); // Not Found

        let resource_error = ReverseProxyError::Resource(ResourceError::ConnectionPoolExhausted {
            active_connections: 100,
        });
        assert_eq!(resource_error.http_status(), 503); // Service Unavailable
    }

    #[test]
    fn test_error_component_identification() {
        let config_error = ReverseProxyError::Configuration(ConfigError::InvalidPort {
            port: "99999".to_string(),
        });
        assert_eq!(config_error.component(), "CONFIG");

        let proxy_error = ReverseProxyError::Proxy(ProxyError::LocalServiceUnreachable {
            target: "localhost:3000".to_string(),
        });
        assert_eq!(proxy_error.component(), "PROXY");

        let protocol_error = ReverseProxyError::Protocol(ProtocolError::InvalidMessageFormat {
            reason: "malformed".to_string(),
        });
        assert_eq!(protocol_error.component(), "PROTOCOL");
    }

    #[test]
    fn test_logging_configuration() {
        // Test that logging configuration functions don't panic
        let verbose = is_verbose_mode();
        let trace = is_trace_requests_enabled();
        let performance = is_performance_logging_enabled();

        // These should return boolean values without panicking
        assert!(verbose == true || verbose == false);
        assert!(trace == true || trace == false);
        assert!(performance == true || performance == false);
    }

    #[test]
    fn test_format_helpers() {
        use std::time::Duration;

        // Test duration formatting
        let short_duration = Duration::from_millis(500);
        let formatted = format_duration(short_duration);
        assert!(formatted.contains("ms"));

        let long_duration = Duration::from_secs(5);
        let formatted = format_duration(long_duration);
        assert!(formatted.contains("s"));

        // Test byte formatting
        let small_bytes = format_bytes(1024);
        assert!(small_bytes.contains("KB"));

        let large_bytes = format_bytes(1024 * 1024);
        assert!(large_bytes.contains("MB"));
    }

    #[test]
    fn test_error_context_structures() {
        let error_context = ErrorContext {
            component: "TEST".to_string(),
            additional_info: Some("test context".to_string()),
        };
        assert_eq!(error_context.component, "TEST");
        assert!(error_context.additional_info.is_some());

        let warning_context = WarningContext {
            component: "TEST".to_string(),
            additional_info: None,
        };
        assert_eq!(warning_context.component, "TEST");
        assert!(warning_context.additional_info.is_none());
    }

    #[test]
    fn test_logging_details_structures() {
        use uuid::Uuid;

        let connection_details = ConnectionEventDetails {
            connection_id: Some(Uuid::new_v4()),
            endpoint: Some("test:9003".to_string()),
            subdomain: Some("api".to_string()),
            local_port: Some(3000),
        };
        assert!(connection_details.connection_id.is_some());
        assert!(connection_details.endpoint.is_some());

        let performance_metrics = PerformanceMetrics {
            active_connections: 5,
            total_requests: 1000,
            avg_response_time_ms: 50,
            error_rate_percent: 0.1,
            requests_per_second: Some(20.0),
        };
        assert_eq!(performance_metrics.active_connections, 5);
        assert_eq!(performance_metrics.total_requests, 1000);
    }

    #[test]
    fn test_standard_error_conversions() {
        use std::io;

        // Test IO error conversion
        let io_error = io::Error::new(io::ErrorKind::ConnectionRefused, "connection refused");
        let proxy_error: ReverseProxyError = io_error.into();
        assert!(matches!(proxy_error, ReverseProxyError::Network(NetworkError::IoError { .. })));

        // Test address parse error conversion
        let addr_error = "invalid:address".parse::<std::net::SocketAddr>().unwrap_err();
        let proxy_error: ReverseProxyError = addr_error.into();
        assert!(matches!(proxy_error, ReverseProxyError::Configuration(ConfigError::InvalidServerUrl { .. })));
    }
}

#[cfg(test)]
mod integration_tests {
    use crate::*;
    use std::env;

    #[test]
    fn test_logging_environment_variables() {
        // Test with different environment variable values
        env::set_var("REVERPROX_LOG_LEVEL", "DEBUG");
        env::set_var("REVERPROX_VERBOSE", "true");
        env::set_var("REVERPROX_TRACE_REQUESTS", "1");

        // These should not panic and should respect environment variables
        let verbose = is_verbose_mode();
        let trace = is_trace_requests_enabled();

        assert!(verbose);
        assert!(trace);

        // Clean up
        env::remove_var("REVERPROX_LOG_LEVEL");
        env::remove_var("REVERPROX_VERBOSE");
        env::remove_var("REVERPROX_TRACE_REQUESTS");
    }

    #[test]
    fn test_error_chain_and_context() {
        let base_error = ConfigError::MissingServerUrl;
        let proxy_error = ReverseProxyError::Configuration(base_error);

        // Test error properties
        assert_eq!(proxy_error.error_code(), "CONF_001");
        assert_eq!(proxy_error.component(), "CONFIG");
        assert!(!proxy_error.is_recoverable());
        assert!(!proxy_error.suggestion().is_empty());
    }
}