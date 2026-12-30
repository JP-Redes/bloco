#!/usr/bin/env bash
# Gera o projeto Android do Tauri (app/src-tauri/gen, fora do Git), com o ícone do Bloco.
# Precisa do SDK e do NDK (ANDROID_HOME e NDK_HOME). Uso, na raiz do projeto: ferramentas/android.sh
set -euo pipefail
cd "$(dirname "$0")/../app"
npm ci --ignore-scripts --no-fund --no-audit
npm run tauri -- android init --ci
npm run tauri -- icon src-tauri/icons/icon.png >/dev/null
cd src-tauri
# o comando acima também cria ícones de outros sistemas, que o projeto não usa
git clean -fdq icons && git checkout -q -- icons

RES=gen/android/app/src/main/res
# o fundo do desenho já é o verde do app: a camada de trás do ícone fica igual
for f in "$RES"/values/themes.xml "$RES"/values-night/themes.xml; do
  grep -q '</style>' "$f" || { echo "O modelo do Tauri mudou: $f"; exit 1; }
  # abre em verde, sem piscar branco antes da interface
  sed -i '0,/<\/style>/s//    <item name="android:windowBackground">#0c2b1d<\/item>\n    <\/style>/' "$f"
done
if [ -f "$RES/values/ic_launcher_background.xml" ]; then
  sed -i 's/#[0-9a-fA-F]\{3,8\}/#0c2b1d/' "$RES/values/ic_launcher_background.xml"
fi
