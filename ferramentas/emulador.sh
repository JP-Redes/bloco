#!/usr/bin/env bash
# Instala o APK no emulador ligado, abre e percorre a demonstração. Uso: ferramentas/emulador.sh <apk> <pasta das telas>
set -euo pipefail
export MSYS_NO_PATHCONV=1 # no Git Bash, não mexe nos caminhos do Android
APK=$1; FOTOS=$2; ID=me.jpdev.bloco
mkdir -p "$FOTOS"
textos() { adb exec-out uiautomator dump /dev/tty 2>/dev/null || true; }
foto() { adb exec-out screencap -p > "$FOTOS/$1.png"; }
falhou() {
  echo "::error::$1"; foto falha
  echo "Em primeiro plano: $(adb shell dumpsys activity activities | grep -m1 ResumedActivity || true)"
  echo "Na tela:"; textos | grep -oE '(text|content-desc)="[^"]+"' | head -40 || true
  adb logcat -d -b crash | tail -60
  adb logcat -d | grep -iE "tauri/|FATAL|Fatal signal|Abort message|Killing.*bloco" | tail -40 || true
  adb logcat -d -s BlocoVoltar
  exit 1
}
espera() { # texto (ou alternativas a|b) na tela em até 60 s
  for _ in $(seq 20); do
    if textos | grep -qE "$1"; then echo "ok: $1"; return; fi
    adb shell pidof $ID >/dev/null || falhou "O app fechou esperando \"$1\""
    sleep 2
  done
  falhou "Não apareceu: $1"
}
toca() { # centro do elemento com o texto
  local b=""
  for _ in 1 2 3 4 5; do
    b=$(textos | tr '>' '\n' | grep -F "\"$1\"" | grep -oE 'bounds="\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]"' | tail -1 | grep -oE '[0-9]+' | tr '\n' ' ' || true)
    [ -z "$b" ] || break
    sleep 2
  done
  [ -n "$b" ] || falhou "Sem o botão: $1"
  read -r x1 y1 x2 y2 <<< "$b"
  adb shell input tap $(((x1 + x2) / 2)) $(((y1 + y2) / 2))
}
folha_e_voltar() { # na entrada: voltar fecha a folha e não sai do app
  toca "Entrar"; espera "Use o mesmo usuário|Verificar de novo"; foto 2-login
  adb shell input keyevent KEYCODE_BACK; sleep 2; foto 2b-voltar
  adb shell dumpsys activity activities | grep -E "ResumedActivity" | grep -q "$ID" || falhou "Voltar saiu do app com a folha aberta"
}
adb install -r "$APK"
adb logcat -c
adb shell am start -W -n $ID/.MainActivity
espera "Ver demonstração"; foto 1-inicio
# o SIGAA pode não atender computadores de fora do Brasil: aí a folha mostra "fora do ar" no lugar dos campos
echo "SIGAA visto deste computador: $(curl -sS -m 15 -o /dev/null -w '%{http_code}' https://sig.ifc.edu.br/sigaa/verTelaLogin.do 2>&1 || true)"
folha_e_voltar; folha_e_voltar
toca "Ver demonstração"; espera "Sua noite"; foto 3-hoje
toca "Semana"; espera "Quem é quem"; foto 4-semana
adb shell input keyevent KEYCODE_BACK; espera "Sua noite"
adb shell input keyevent KEYCODE_HOME; sleep 2
adb shell am start -W -n $ID/.MainActivity
espera "Sua noite"
# o Android recria a tela: letra maior, e sair com voltar e abrir de novo
adb shell settings put system font_scale 1.3; sleep 4
espera "Sua noite|Ver demonstração"; foto 5-letra-maior # com letra grande, o aviso do SIGAA chega e os botões não podem sair do lugar
if textos | grep -q "Ver demonstração"; then folha_e_voltar; else
  toca "Semana"; espera "Quem é quem"; adb shell input keyevent KEYCODE_BACK; espera "Sua noite"
fi
adb shell settings put system font_scale 1.0; sleep 4
espera "Sua noite|Ver demonstração"
for _ in 1 2 3 4 5; do
  adb shell dumpsys activity activities | grep -E "ResumedActivity" | grep -q "$ID" || break
  adb shell input keyevent KEYCODE_BACK; sleep 2
done
if adb shell dumpsys activity activities | grep -E "ResumedActivity" | grep -q "$ID"; then falhou "Voltar não sai do app"; fi
adb shell am start -W -n $ID/.MainActivity
espera "Sua noite|Ver demonstração"; foto 6-reaberto
if adb logcat -d -b crash | grep -q "$ID"; then falhou "O app registrou uma falha"; fi
echo "Emulador: tudo certo."
