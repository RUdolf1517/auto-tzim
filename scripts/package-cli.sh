#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 3 ]]; then
    echo "Usage: bash scripts/package-cli.sh TARGET BINARY OUTPUT_DIR" >&2
    exit 2
fi

target="$1"
binary="$2"
output="$3"
case "$target" in
    aarch64-apple-darwin|x86_64-apple-darwin|aarch64-unknown-linux-musl|x86_64-unknown-linux-musl) ;;
    *) echo "Unsupported release target: $target" >&2; exit 1 ;;
esac

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$output" "$tmp/package" "$tmp/check"
install -m 755 "$binary" "$tmp/package/auto-tzim"
install -m 644 LICENSE "$tmp/package/LICENSE"
name="auto-tzim-$target"
install -m 755 "$tmp/package/auto-tzim" "$output/$name"
COPYFILE_DISABLE=1 tar -czf "$output/$name.tar.gz" -C "$tmp/package" auto-tzim LICENSE
tar -xzf "$output/$name.tar.gz" -C "$tmp/check"
cmp "$output/$name" "$tmp/check/auto-tzim"
cmp LICENSE "$tmp/check/LICENSE"
version=$("$tmp/check/auto-tzim" --version)
echo "$version"
if [[ ${GITHUB_REF_TYPE:-} == tag && "$version" != "auto-tzim ${GITHUB_REF_NAME#v}" ]]; then
    echo "The binary version must match the release tag $GITHUB_REF_NAME" >&2
    exit 1
fi
