#!/bin/sh
# Cross-compile the Rust core for Android and drop it into the app's jniLibs.
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/../core"
SDK="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}"
cargo ndk -t arm64-v8a --platform 29 -o ../android/app/src/main/jniLibs build -p overpoke-jni --release
