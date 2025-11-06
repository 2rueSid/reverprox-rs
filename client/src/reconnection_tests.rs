#[cfg(test)]
mod tests {
    use crate::connection::ConnectionManager;
    use crate::config::ClientConfig;
    use std::time::Duration;

    fn create_test_config() -> ClientConfig {
        ClientConfig {
            server_endpoint: "127.0.0.1:9003".parse().unwrap(),
            local_port: 3000,
            subdomain: "test".to_string(),
            server_cert_path: None,
            reconnect_attempts: 3,
            reconnect_delay: Duration::from_millis(100), // Short delay for testing
            local_mode: true,
        }
    }

    #[test]
    fn test_connection_manager_creation() {
        let config = create_test_config();
        let _manager = ConnectionManager::new(config.clone());
        
        // Test that ConnectionManager can be created without panicking
        // We can't test private fields, but successful creation is sufficient
    }

    #[tokio::test]
    async fn test_connection_manager_initialization() {
        // Initialize crypto provider for rustls
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        
        let config = create_test_config();
        let mut manager = ConnectionManager::new(config);
        
        // Test initialization (this will fail without a real server, but shouldn't panic)
        let result = manager.initialize().await;
        
        // Should succeed in creating endpoint even without server
        assert!(result.is_ok());
    }

    #[test]
    fn test_connection_state_getters() {
        let config = create_test_config();
        let manager = ConnectionManager::new(config);
        
        // Test initial state using public getters
        assert!(manager.get_connection().is_none());
        assert!(manager.get_connection_id().is_none());
    }

    #[test]
    fn test_config_values() {
        let config = create_test_config();
        
        // Test that config values are set correctly
        assert_eq!(config.reconnect_attempts, 3);
        assert_eq!(config.reconnect_delay, Duration::from_millis(100));
        assert_eq!(config.local_port, 3000);
        assert_eq!(config.subdomain, "test");
        assert!(config.local_mode);
    }
}