#[cfg(test)]
mod tests {
    use crate::http::{ConnectionRegistry, PingManager, ConnectionHealthStatus};
    use std::{sync::Arc, time::Duration};
    use uuid::Uuid;

    #[tokio::test]
    async fn test_connection_health_status_updates() {
        let registry = Arc::new(ConnectionRegistry::new());
        let connection_id = Uuid::new_v4();

        // Test successful ping updates
        registry.update_ping_status(connection_id, true).await;
        
        // Since there's no connection registered, this should not panic
        // but also won't update anything
        
        // Test failed ping updates
        registry.update_ping_status(connection_id, false).await;
    }

    #[tokio::test]
    async fn test_cleanup_unhealthy_connections() {
        let registry = Arc::new(ConnectionRegistry::new());
        
        // Test cleanup with no connections
        let removed = registry.cleanup_unhealthy_connections(3).await;
        assert!(removed.is_empty());
    }

    #[tokio::test]
    async fn test_ping_manager_creation() {
        let registry = Arc::new(ConnectionRegistry::new());
        let _ping_manager = PingManager::new(
            registry,
            Duration::from_secs(30),
            Duration::from_secs(10),
            3,
        );
        
        // Test that PingManager can be created successfully
        // We can't test private fields, but creation success is sufficient
    }

    #[test]
    fn test_connection_health_status_enum() {
        // Test that all health status variants can be created
        let healthy = ConnectionHealthStatus::Healthy;
        let warning = ConnectionHealthStatus::Warning;
        let unhealthy = ConnectionHealthStatus::Unhealthy;
        let failed = ConnectionHealthStatus::Failed;

        assert_eq!(healthy, ConnectionHealthStatus::Healthy);
        assert_eq!(warning, ConnectionHealthStatus::Warning);
        assert_eq!(unhealthy, ConnectionHealthStatus::Unhealthy);
        assert_eq!(failed, ConnectionHealthStatus::Failed);
    }

    #[tokio::test]
    async fn test_get_all_connections_empty() {
        let registry = Arc::new(ConnectionRegistry::new());
        let connections = registry.get_all_connections().await;
        assert!(connections.is_empty());
    }
}