#!/usr/bin/env bash
# Generates src/generated from the grammars in grammar/. moon runs it before
# every Rust task of the parser; the output is not checked in. Needs Java,
# which mise installs.
set -euo pipefail

# The antlr4rust build of the ANTLR tool. Its version must match the
# `antlr4rust` runtime version in the workspace Cargo.toml.
TOOL_VERSION="0.6.0"
TOOL_URL="https://github.com/antlr4rust/antlr4/releases/download/v${TOOL_VERSION}/antlr4-4.13.3-SNAPSHOT-complete.jar"
TOOL_SHA256="391e77311794f7c8fed2bc6d291f54b04725e37456d79e1981edfd3fc919b677"

# The root grammars: Esterel, and the kernel calculus. Imported grammars are
# found through -lib.
GRAMMARS=(Esterel.g4 Kernel.g4)

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
jar="$root/.antlr/antlr4rust-tool-${TOOL_VERSION}.jar"
out="$root/src/generated"

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d' ' -f1
    else
        shasum -a 256 "$1" | cut -d' ' -f1
    fi
}

# mise provides Java (see mise.toml). JAVA overrides it.
java_bin="${JAVA:-java}"
if ! "$java_bin" -version >/dev/null 2>&1; then
    echo "error: no working Java found. Run this through mise, or set JAVA to a java binary." >&2
    exit 1
fi

if [[ ! -f "$jar" ]]; then
    mkdir -p "$(dirname "$jar")"
    curl --fail --silent --show-error --location --output "$jar.download" "$TOOL_URL"
    mv "$jar.download" "$jar"
fi

actual="$(sha256_of "$jar")"
if [[ "$actual" != "$TOOL_SHA256" ]]; then
    echo "error: checksum mismatch for $jar" >&2
    echo "  expected $TOOL_SHA256" >&2
    echo "  actual   $actual" >&2
    exit 1
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# Run from grammar/ so that the "Generated from" header holds a stable path.
cd "$root/grammar"
"$java_bin" -jar "$jar" -Dlanguage=Rust -Werror -lib . -Xexact-output-dir -o "$tmp" "${GRAMMARS[@]}"

mkdir -p "$out"
rm -f "$out"/*.rs
cp "$tmp"/*.rs "$out"/
echo "generated $(ls "$out" | wc -l | tr -d ' ') files in src/generated"
