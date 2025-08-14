#!/bin/bash

echo "🔧 Testing ping/pong fix..."

# Build the project
echo "📦 Building project..."
cargo build --release

echo "✅ Build completed!"
echo ""
echo "🧪 To test the ping fix:"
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
echo "4. Watch the server logs for:"
echo "   - 'Ping successful for subdomain myapp' (should appear every 30 seconds)"
echo "   - No more 'Headers are incomplete' errors"
echo "   - No more 'sending stopped by peer' errors"
echo ""
echo "5. Test HTTP requests (Terminal 4):"
echo "   curl -H \"Host: myapp.localhost\" http://localhost:8080/"
echo ""
echo "🎯 The fix ensures ping/pong messages use the same QUIC stream correctly."