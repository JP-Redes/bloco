#!/usr/bin/env bash
# Instala o Trunk (monta a interface) numa versão fixa e conferida. Uso: ferramentas/trunk.sh <pasta>
set -euo pipefail
VERSAO=0.22.3
SHA=755255661b7742c87dcf7f966d71c5b0b36cc45ab937305f3a5d297c46f5e797
T=$(mktemp -d)
curl -fsSL --retry 3 -o "$T/trunk.tar.gz" "https://github.com/trunk-rs/trunk/releases/download/v$VERSAO/trunk-x86_64-unknown-linux-gnu.tar.gz"
echo "$SHA  $T/trunk.tar.gz" | sha256sum -c -
mkdir -p "$1"
tar -xzf "$T/trunk.tar.gz" -C "$1" trunk
