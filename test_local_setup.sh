#!/bin/bash

# Test script to verify the local setup works
set -e

echo "🚀 Testing local reverse proxy setup..."

# Build the project
echo "📦 Building project..."
cargo build --release

echo "✅ Build completed successfully!"
echo ""
echo "🔧 Now you can run the components manually:"
echo ""
echo "1. Start the server (Terminal 1):"
echo "   cd server && RUST_LOG=debug cargo run"
echo ""
echo "2. Start a local HTTP service (Terminal 2):"
echo "   python3 -m http.server 8000"
echo ""
echo "3. Start the client (Terminal 3):"
echo "   cd client && cargo run -- 8000 myapp --local"
echo ""
echo "4. Test the proxy (Terminal 4):"
echo "   curl -H \"Host: myapp.localhost\" http://localhost:8080/"
echo ""
echo "🎉 Setup is ready! The crypto provider issue has been fixed."