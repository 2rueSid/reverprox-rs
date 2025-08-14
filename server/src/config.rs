use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    _ipv4: IpAddr,
    _port: u16,

    pub host: SocketAddr,
    pub http_bind_addr: SocketAddr,
    pub request_timeout: Duration,
    pub health_check_interval: Duration,
    pub ping_timeout: Duration,
    pub failure_threshold: u32,
}

impl Config {
    pub fn new() -> Config {
        let ipv4 = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let port = 9003;
        let http_port = 8080; // Default HTTP port for local testing

        let host = SocketAddr::new(ipv4, port);
        let http_bind_addr = SocketAddr::new(ipv4, http_port);

        // Load health monitoring configuration from environment variables
        let health_check_interval = Self::get_health_check_interval();
        let ping_timeout = Self::get_ping_timeout();
        let failure_threshold = Self::get_failure_threshold();

        Config {
            _ipv4: ipv4,
            _port: port,
            host,
            http_bind_addr,
            request_timeout: Duration::from_secs(30),
            health_check_interval,
            ping_timeout,
            failure_threshold,
        }
    }

    fn get_health_check_interval() -> Duration {
        match env::var("REVERPROX_HEALTH_CHECK_INTERVAL") {
            Ok(interval_str) => {
                match interval_str.parse::<u64>() {
                    Ok(seconds) => Duration::from_secs(seconds),
                    Err(_) => {
                        eprintln!("Warning: Invalid REVERPROX_HEALTH_CHECK_INTERVAL, using default (30s)");
                        Duration::from_secs(30)
                    }
                }
            }
            Err(_) => Duration::from_secs(30), // Default: 30 seconds
        }
    }

    fn get_ping_timeout() -> Duration {
        match env::var("REVERPROX_PING_TIMEOUT") {
            Ok(timeout_str) => {
                match timeout_str.parse::<u64>() {
                    Ok(seconds) => Duration::from_secs(seconds),
                    Err(_) => {
                        eprintln!("Warning: Invalid REVERPROX_PING_TIMEOUT, using default (10s)");
                        Duration::from_secs(10)
                    }
                }
            }
            Err(_) => Duration::from_secs(10), // Default: 10 seconds
        }
    }

    fn get_failure_threshold() -> u32 {
        match env::var("REVERPROX_FAILURE_THRESHOLD") {
            Ok(threshold_str) => {
                match threshold_str.parse::<u32>() {
                    Ok(threshold) => threshold,
                    Err(_) => {
                        eprintln!("Warning: Invalid REVERPROX_FAILURE_THRESHOLD, using default (3)");
                        3
                    }
                }
            }
            Err(_) => 3, // Default: 3 consecutive failures
        }
    }
}
