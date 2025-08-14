# Requirements Document

## Introduction

This document outlines the requirements for a reverse proxy terminal utility that enables users to expose local HTTP services to the internet through a self-hosted solution similar to ngrok. The system consists of a client daemon that runs locally and a server that runs in the cloud, connected via a long-lasting QUIC connection. The utility allows users to proxy local HTTP services (e.g., running on localhost:3000) to public URLs with custom subdomains.

## Requirements

### Requirement 1: Client Command Line Interface

**User Story:** As a developer, I want to run a simple command to expose my local HTTP service, so that I can quickly share my development work with others.

#### Acceptance Criteria

1. WHEN the user runs `reverprox 3000 api` THEN the system SHALL establish a connection to the remote server and expose the local service on port 3000 via the subdomain "api"
2. WHEN the user provides invalid port numbers THEN the system SHALL display an error message and exit gracefully
3. WHEN the user provides invalid domain names THEN the system SHALL validate the domain format and display appropriate error messages. Valid are Strings with numbers or special characters.
4. WHEN the connection is established THEN the system SHALL display the public URL where the service is accessible (e.g., "api.reverprox.com")
5. WHEN the user terminates the command (Ctrl+C) THEN the system SHALL gracefully close the QUIC connection and clean up resources


### Requirement 2: QUIC Connection Management

**User Story:** As a system administrator, I want the client to maintain a reliable long-lasting connection to the server, so that the proxy service remains available without frequent reconnections.

#### Acceptance Criteria

1. WHEN the client starts THEN the system SHALL initiate a bidirectional QUIC connection to the configured remote server using the existing message protocol
2. WHEN the connection is established THEN the system SHALL send an InitializationMessage with client address and proxy target details
3. WHEN the connection drops unexpectedly THEN the system SHALL attempt to reconnect automatically with exponential backoff
4. WHEN the server sends Ping messages THEN the client SHALL respond appropriately to maintain the connection
5. WHEN the client receives connection rejection THEN the system SHALL display the reason and exit gracefully
6. Pings requests should be sent with some acceptable interval. QUIC allows to specify the interval, or how long the connection should last, but still this mechanism needs to be in place.

### Requirement 3: HTTP Request Proxying

**User Story:** As a user accessing the public URL, I want my HTTP requests to be forwarded to the local service seamlessly, so that I can interact with the application as if it were directly accessible.

#### Acceptance Criteria

1. WHEN an HTTP request arrives at the public URL THEN the server SHALL forward the complete raw HTTP request (headers, body, method) to the appropriate client via QUIC using MessageType::Data
2. WHEN the client receives a Data message with HTTP content THEN the system SHALL forward the raw HTTP to the configured local port using TCP
3. WHEN the local server responds THEN the client SHALL capture the complete HTTP response and send it back via QUIC using MessageType::Data
4. WHEN the server receives the Data message response from the client THEN the system SHALL forward the raw HTTP response to the original requester
5. WHEN the local server is unreachable THEN the client SHALL send an appropriate HTTP 502 Bad Gateway response back to the server

### Requirement 4: Server Connection Management

**User Story:** As a service provider, I want the server to manage multiple client connections efficiently, so that multiple users can use the service simultaneously.

#### Acceptance Criteria

1. WHEN a client connects THEN the server SHALL store the connection with the requested subdomain mapping
2. WHEN multiple clients request the same subdomain THEN the server SHALL reject subsequent requests with an appropriate error
3. WHEN a client disconnects THEN the server SHALL remove the subdomain mapping and free the resources
4. WHEN an HTTP request arrives for a subdomain THEN the server SHALL route it to the correct client connection
5. WHEN a client becomes unresponsive THEN the server SHALL detect this via health checks and clean up the connection

### Requirement 5: HTTP Interface and Routing

**User Story:** As an end user, I want to access the proxied service via a predictable public URL format, so that I can easily share and bookmark the service.

#### Acceptance Criteria

1. WHEN the server receives HTTP requests on the public interface THEN the system SHALL extract the subdomain from the Host header
2. WHEN a request is received for a registered subdomain THEN the server SHALL route it to the corresponding client
3. WHEN a request is received for an unregistered subdomain THEN the server SHALL return a 404 Not Found response
4. WHEN the server processes requests THEN the system SHALL preserve all HTTP headers, methods, and body content
5. WHEN responses are returned THEN the system SHALL maintain proper HTTP status codes and headers

### Requirement 6: Configuration and Security

**User Story:** As a system administrator, I want to configure the server endpoint and ensure secure communication, so that the service is both flexible and secure.

#### Acceptance Criteria

1. WHEN the client starts THEN the system SHALL read configuration for the remote server URL from a config file or environment variables
2. WHEN establishing QUIC connections THEN the system SHALL use TLS encryption for all communication
3. WHEN the server starts THEN the system SHALL generate or load TLS certificates for secure communication
4. WHEN clients connect THEN the server SHALL validate connection authenticity using TLS
5. WHEN handling HTTP traffic THEN the system SHALL not log or store sensitive request/response data

### Requirement 7: Error Handling and Monitoring

**User Story:** As a developer using the tool, I want clear error messages and connection status information, so that I can troubleshoot issues effectively.

#### Acceptance Criteria

1. WHEN errors occur THEN the system SHALL display descriptive error messages with suggested solutions
2. WHEN the connection status changes THEN the system SHALL log the status change with timestamps
3. WHEN the local server is unreachable THEN the client SHALL log the error and return HTTP 502 Bad Gateway
4. WHEN QUIC connection fails THEN the system SHALL display network-related troubleshooting information
5. WHEN the system runs in verbose mode THEN the system SHALL display detailed request/response flow information

### Requirement 8: Resource Management

**User Story:** As a system user, I want the utility to use system resources efficiently, so that it doesn't impact other applications on my machine.

#### Acceptance Criteria

1. WHEN the client is idle THEN the system SHALL use minimal CPU and memory resources
2. WHEN handling concurrent requests THEN the system SHALL process them efficiently without blocking
3. WHEN the connection is terminated THEN the system SHALL clean up all allocated resources
4. WHEN memory usage grows THEN the system SHALL implement appropriate limits to prevent memory leaks
5. WHEN file descriptors are used THEN the system SHALL properly close them to prevent resource exhaustion