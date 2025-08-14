#!/bin/bash

# Comprehensive test runner for reverse proxy terminal utility

set -e

echo "=========================================="
echo "Reverse Proxy Terminal Utility Test Suite"
echo "=========================================="

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Function to print colored output
print_status() {
    echo -e "${GREEN}[INFO]${NC} $1"
}

print_warning() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

print_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

# Set test environment
export RUST_LOG=info
export TEST_TIMEOUT=60

print_status "Building project..."
if ! cargo build --release; then
    print_error "Build failed!"
    exit 1
fi

print_status "Running unit tests..."
if ! cargo test --lib --all; then
    print_error "Unit tests failed!"
    exit 1
fi

print_status "Running integration tests..."
if ! cargo test --test integration --release -- --test-threads=1; then
    print_error "Integration tests failed!"
    exit 1
fi

print_status "Running performance tests..."
if ! cargo test --test performance --release -- --test-threads=1; then
    print_error "Performance tests failed!"
    exit 1
fi

print_status "Running CLI validation tests..."
# Test invalid port
if cargo run --bin reverprox -- 0 test 2>/dev/null; then
    print_error "CLI should reject invalid port 0"
    exit 1
fi

# Test invalid subdomain
if cargo run --bin reverprox -- 8080 -invalid 2>/dev/null; then
    print_error "CLI should reject invalid subdomain starting with hyphen"
    exit 1
fi

print_status "All tests passed successfully!"

echo ""
echo "=========================================="
echo "Test Summary:"
echo "  ✓ Unit tests"
echo "  ✓ Integration tests"
echo "  ✓ Performance tests"
echo "  ✓ CLI validation tests"
echo "=========================================="
echo ""

print_status "To run individual test suites:"
echo "  Unit tests:        cargo test --lib --all"
echo "  Integration tests: cargo test --test integration"
echo "  Performance tests: cargo test --test performance"
echo "  Manual testing:    See docs/testing.md"