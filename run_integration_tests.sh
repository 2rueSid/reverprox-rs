#!/bin/bash

# Integration test runner script for reverse proxy terminal utility

set -e

echo "Building project..."
cargo build --release

echo "Running integration tests..."

# Set test environment variables
export RUST_LOG=debug
export TEST_TIMEOUT=30

# Run the integration tests
cargo test --test integration --release -- --test-threads=1 --nocapture

echo "Integration tests completed successfully!"