# CLI Documentation

## Overview

The `reverprox` command-line tool is a reverse proxy client that exposes local HTTP services to the internet through a secure QUIC tunnel. It connects to a remote server and creates a public URL that forwards requests to your local development server.

## Installation

Build from source:

```bash
cargo build --release --package reverprox
```

The binary will be available at `target/release/reverprox`.

## Usage

### Basic Syntax

```bash
reverprox <PORT> <SUBDOMAIN> [OPTIONS]
```

### Arguments

- `<PORT>`: Local port to proxy (1-65535)
  - The port where your local HTTP service is running
  - Must be a valid port number between 1 and 65535
- `<SUBDOMAIN>`: Subdomain to use for the public URL
  - Will be used to create the public URL: `https://<subdomain>.example.com`
  - Can contain letters, numbers, hyphens, and underscores
  - Cannot start or end with a hyphen
  - Maximum length of 63 characters

### Options

- `--local`: Enable local testing mode

  - Connects to a local server instance instead of the remote server
  - Uses `127.0.0.1:9003` as the server endpoint
  - Useful for development and testing

- `-h, --help`: Print help information
- `-V, --version`: Print version information

## Environment Variables

The following environment variables can be used to configure the client:

### Required (when not using --local)

- `REVERPROX_SERVER_URL`: Server endpoint address
  - Format: `host:port` (e.g., `example.com:9003` or `127.0.0.1:9003`)
  - Required when not using the `--local` flag

### Optional

- `REVERPROX_CERT_PATH`: Path to server certificate file

  - Used for custom certificate validation
  - File must exist at the specified path

- `REVERPROX_RECONNECT_ATTEMPTS`: Number of reconnection attempts (default: 5)

  - Must be a positive integer
  - Controls how many times the client will attempt to reconnect on connection failure

- `REVERPROX_RECONNECT_DELAY`: Delay between reconnection attempts in seconds (default: 2)
  - Must be a positive integer
  - Time to wait between reconnection attempts

## Examples

### Basic Usage (Production)

```bash
# Set the server URL
export REVERPROX_SERVER_URL="proxy.example.com:9003"

# Expose local port 3000 as "myapp" subdomain
reverprox 3000 myapp
```

This will create a public URL like `https://myapp.proxy.example.com` that forwards to `http://localhost:3000`.

### Local Testing Mode

```bash
# No server URL needed in local mode
reverprox 8080 testapp --local
```

This connects to a local server instance at `127.0.0.1:9003` for testing purposes.

### With Custom Configuration

```bash
# Set environment variables
export REVERPROX_SERVER_URL="proxy.example.com:9003"
export REVERPROX_CERT_PATH="/path/to/server.crt"
export REVERPROX_RECONNECT_ATTEMPTS="10"
export REVERPROX_RECONNECT_DELAY="5"

# Run the client
reverprox 3000 api
```

## Error Handling

The client provides clear error messages for common issues:

### Invalid Port

```bash
$ reverprox 0 myapp
error: invalid value '0' for '<PORT>': Port must be between 1 and 65535
```

### Invalid Subdomain

```bash
$ reverprox 3000 -invalid
error: invalid value '-invalid' for '<SUBDOMAIN>': Subdomain cannot start or end with a hyphen
```

### Missing Server URL

```bash
$ reverprox 3000 myapp
Configuration error: REVERPROX_SERVER_URL environment variable is required when not using --local mode
```

### Invalid Certificate Path

```bash
$ export REVERPROX_CERT_PATH="/nonexistent/cert.pem"
$ reverprox 3000 myapp --local
Configuration error: Certificate file does not exist: /nonexistent/cert.pem
```

## Exit Codes

- `0`: Success
- `1`: Configuration error or runtime error

## Security Considerations

- The client establishes a secure QUIC connection to the server
- All traffic between client and server is encrypted
- Local services are only accessible through the secure tunnel
- Certificate validation can be customized using `REVERPROX_CERT_PATH`

## Troubleshooting

### Connection Issues

1. Verify the server URL is correct and reachable
2. Check firewall settings for the QUIC port
3. Ensure the local service is running on the specified port
4. Try using `--local` flag for local testing

### Subdomain Conflicts

If you receive a subdomain conflict error, choose a different subdomain name. Subdomains are allocated on a first-come, first-served basis.

### Performance Issues

- Monitor connection health using the built-in ping mechanism
- Check network latency between client and server
- Verify local service response times
