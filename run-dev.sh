#!/bin/sh
# Build and run aimoxide on http://localhost:${PORT:-8000}.
set -eu
cd "$(dirname "$0")"
cargo build --release -p aimoxide
./target/release/aimoxide --install-home home
exec ./target/release/aimoxide -t nsconfig.tcl
