use clap::Parser;

/// A reverse proxy terminal utility that exposes local HTTP services to the internet
#[derive(Parser, Debug)]
#[command(name = "reverprox")]
#[command(about = "Expose local HTTP services through a secure QUIC tunnel")]
#[command(version = "0.1.0")]
pub struct Cli {
    /// Local port to proxy (1-65535)
    #[arg(value_parser = validate_port)]
    pub port: u16,

    /// Subdomain to use for the public URL
    #[arg(value_parser = validate_subdomain)]
    pub subdomain: String,

    /// Enable local testing mode (connects to localhost server)
    #[arg(long)]
    pub local: bool,
}

fn validate_port(s: &str) -> Result<u16, String> {
    match s.parse::<u16>() {
        Ok(port) if port > 0 => Ok(port),
        Ok(_) => Err("Port must be between 1 and 65535".to_string()),
        Err(_) => Err("Port must be a valid number".to_string()),
    }
}

fn validate_subdomain(s: &str) -> Result<String, String> {
    if s.is_empty() {
        return Err("Subdomain cannot be empty".to_string());
    }

    // Check for valid subdomain format (alphanumeric, hyphens, underscores)
    if !s
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    {
        return Err(
            "Subdomain can only contain letters, numbers, hyphens, and underscores".to_string(),
        );
    }

    // Check length constraints
    if s.len() > 63 {
        return Err("Subdomain cannot be longer than 63 characters".to_string());
    }

    // Cannot start or end with hyphen
    if s.starts_with('-') || s.ends_with('-') {
        return Err("Subdomain cannot start or end with a hyphen".to_string());
    }

    Ok(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_port() {
        assert!(validate_port("3000").is_ok());
        assert!(validate_port("80").is_ok());
        assert!(validate_port("65535").is_ok());

        assert!(validate_port("0").is_err());
        assert!(validate_port("65536").is_err());
        assert!(validate_port("abc").is_err());
        assert!(validate_port("-1").is_err());
    }

    #[test]
    fn test_validate_subdomain() {
        // Valid subdomains
        assert!(validate_subdomain("api").is_ok());
        assert!(validate_subdomain("my-app").is_ok());
        assert!(validate_subdomain("app123").is_ok());
        assert!(validate_subdomain("test_env").is_ok());
        assert!(validate_subdomain("a").is_ok());

        // Invalid subdomains
        assert!(validate_subdomain("").is_err());
        assert!(validate_subdomain("-api").is_err());
        assert!(validate_subdomain("api-").is_err());
        assert!(validate_subdomain("api.com").is_err());
        assert!(validate_subdomain("api@test").is_err());
        assert!(validate_subdomain(&"a".repeat(64)).is_err());
    }
}
