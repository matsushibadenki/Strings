#!/bin/bash
# Run on macOS with Xcode and Rust installed.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="${HOME}/.cargo/bin:${PATH}"
export MACOSX_DEPLOYMENT_TARGET=15.0
build_dir=".build/au-check"
cargo build --offline --locked --manifest-path NativeEngine/Cargo.toml --target-dir "$build_dir/cargo"
xcrun swiftc -target "$(uname -m)-apple-macosx15.0" \
    -module-cache-path "$build_dir/modules" -import-objc-header NativeEngine/StringsDSP.h \
    Strings/StringsModel.swift Strings/StringsMIDI.swift Strings/PerformanceParameter.swift \
    AudioUnit/StringsAudioUnit.swift Tests/AUParameterChecks.swift \
    -L "$build_dir/cargo/debug" -lstrings_native -o "$build_dir/check"
"$build_dir/check"
