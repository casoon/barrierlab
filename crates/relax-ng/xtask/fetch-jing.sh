#!/usr/bin/env bash
# Fetches jing, the reference RELAX NG validator, for `tests/jing.rs` into
# xtask/.cache/jing/ (gitignored; nothing of it is committed or shipped).
#
# Source: https://github.com/relaxng/jing-trang, release V20241231 (BSD-3-Clause)
# Requires: curl, unzip, sha256sum or shasum; Java only to run the test.

set -euo pipefail

readonly version=20241231
readonly sha256=d11a765f9106e398e01d66aaffb629beb1da21f8a716299e2930a751130bfad2
readonly url="https://github.com/relaxng/jing-trang/releases/download/V${version}/jing-${version}.zip"

cache="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/.cache"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT

curl -fsSL -o "${work}/jing.zip" "${url}"
if command -v sha256sum >/dev/null 2>&1; then
    sum="$(sha256sum "${work}/jing.zip" | cut -d' ' -f1)"
else
    sum="$(shasum -a 256 "${work}/jing.zip" | cut -d' ' -f1)"
fi
if [[ "${sum}" != "${sha256}" ]]; then
    echo "error: jing-${version}.zip has sha256 ${sum}, expected ${sha256}" >&2
    exit 1
fi
unzip -q "${work}/jing.zip" -d "${work}"
mkdir -p "${cache}"
rm -rf "${cache}/jing"
mv "${work}/jing-${version}" "${cache}/jing"
echo "jing ${version} in ${cache}/jing"
