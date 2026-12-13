#!/bin/bash
# SPDX-License-Identifier: MPL-2.0
# dev/fetch-nsh.sh [windows]: the nsh (Native Shell, longbridge/nsh) the
# desktop GUI is packaged with, for Linux x86_64, into
# ~/nsh-sdk/VERSION/nsh; its last line is the folder of its `nsh` (in CI
# the steps after this one find it on PATH). With `windows` also nsh's
# Windows runner, where `nsh package --target windows` looks for it
# (beside nsh's bin/, in x86_64-pc-windows-msvc/bin): the Windows GUI is
# packaged on Linux. Each download is checked against the sha256 written here and
# kept, so a second run fetches nothing. The values are this version's
# files as they were when it was taken up: a release whose file is
# changed later does not get in. With another version, write its values
# here. (The Mac's, for the iPhone app: ios/fetch-nsh.sh, the same
# version.)
set -euo pipefail
version=v0.9.0
sdk=$HOME/nsh-sdk/${version#v}
mkdir -p "$sdk"

# fetch NAME SHA256: the release's file NAME into $sdk, checked.
fetch() {
  local name=$1 want=$2
  if [ ! -f "$sdk/$name" ]; then
    curl -fsSL -o "$sdk/$name.part" \
      "https://github.com/longbridge/nsh/releases/download/$version/$name"
    local got
    got=$(sha256sum "$sdk/$name.part" | cut -d' ' -f1)
    [ "$want" = "$got" ] || { echo "$name: checksum mismatch" >&2; rm -f "$sdk/$name.part"; exit 1; }
    mv "$sdk/$name.part" "$sdk/$name"
  fi
}

fetch nsh-linux-x86_64.tar.gz d6fd87bed647299bafbe81da9b1f5d65a035e4c8af420a237c285cbd632cd200
[ -x "$sdk/nsh/bin/nsh" ] || tar -xzf "$sdk/nsh-linux-x86_64.tar.gz" -C "$sdk"

if [ "${1:-}" = windows ]; then
  fetch nsh-windows-x86_64.zip 2fded0e8d9634a81e4d9cabba297a7e1a17786664f318eb19851c873e856a8c4
  runner=$sdk/nsh/x86_64-pc-windows-msvc/bin
  mkdir -p "$runner"
  unzip -o -q -j "$sdk/nsh-windows-x86_64.zip" nsh/runtime/windows/nsh-windows-app.exe -d "$runner"
fi

[ -z "${GITHUB_PATH:-}" ] || echo "$sdk/nsh/bin" >> "$GITHUB_PATH"
echo "$sdk/nsh/bin"
