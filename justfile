set shell := ["bash", "-euo", "pipefail", "-c"]

prefix := home_directory() + "/.local"
destdir := ""
app_id := "io.github.illyayalovyy.axiolog"

default:
    @just --list

# Build an optimized native executable. Optionally link an older glibc.
build:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/src"
    export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build -ffile-prefix-map=$PWD=/src"
    export CXXFLAGS="${CXXFLAGS:-} -ffile-prefix-map=$HOME=/build -ffile-prefix-map=$PWD=/src"
    args=()
    if [[ -n "${AXIOLOG_LIBDIR:-}" ]]; then
        args+=(-L "native=$AXIOLOG_LIBDIR")
    fi
    cargo rustc --release --locked --bin axiolog -- "${args[@]}"

# Build and install locally. Override prefix and destdir for staging.
install: build _install

_install:
    install -Dm755 target/release/axiolog "{{destdir}}{{prefix}}/bin/axiolog"
    install -Dm644 packaging/{{app_id}}.desktop "{{destdir}}{{prefix}}/share/applications/{{app_id}}.desktop"
    install -Dm644 packaging/{{app_id}}.svg "{{destdir}}{{prefix}}/share/icons/hicolor/scalable/apps/{{app_id}}.svg"
    install -Dm644 LICENSE "{{destdir}}{{prefix}}/share/licenses/axiolog/LICENSE"

# Show the application version.
version:
    @python3 packaging/version.py

# Advance the semantic version in both Cargo files.
bump level="patch":
    @python3 packaging/version.py "{{level}}"

# Check version, formatting, lints and tests.
check:
    python3 packaging/version.py check
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked

# Package the native desktop app for Fedora 44, Fedora 45 and Ubuntu.
artifacts:
    bash packaging/artifacts.sh
