#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
JNI=android/app/src/main/jniLibs
KT=android/app/src/main/java

cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o "$JNI" build -p ld-ffi --release

cargo ndk -t arm64-v8a build -p ld-ffi
cargo run -p ld-ffi --features cli --bin uniffi-bindgen generate \
  --library target/aarch64-linux-android/debug/libld_ffi.so \
  --language kotlin --out-dir "$KT"

echo "Готово: $JNI и $KT/uniffi/ld_ffi/ld_ffi.kt"