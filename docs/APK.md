# Gerar o APK

O GitHub Actions faz tudo (`apk.yml`): um job compila sem segredos, outro abre o app num emulador e, se os dois passarem, o último assina e publica.

## 1. Chave de assinatura (uma vez só)

O Android só atualiza um app por cima do outro se os dois tiverem a mesma chave. **Se ela se perder, todos precisam desinstalar.** Precisa do Java (o `keytool` vem junto):

```bash
keytool -genkeypair -v -storetype PKCS12 -keystore bloco.keystore -alias bloco -keyalg RSA -keysize 4096 -validity 10000
base64 -w0 bloco.keystore | gh secret set ANDROID_KEYSTORE_BASE64 --repo JP-Redes/bloco
gh secret set ANDROID_KEYSTORE_PASSWORD --repo JP-Redes/bloco
```

No PowerShell, a segunda linha é:

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("$PWD\bloco.keystore")) | gh secret set ANDROID_KEYSTORE_BASE64 --repo JP-Redes/bloco
```

Guarde o arquivo e a senha fora do repositório. O `.gitignore` já recusa `*.keystore`.

## 2. Publicar uma versão

1. Mude `version` no `Cargo.toml` da raiz e em `app/src-tauri/tauri.conf.json`, rode `cargo check` (atualiza o `Cargo.lock`) e envie para a `main`.
2. Crie a tag anotada. As linhas `- ` viram as novidades mostradas no app (até 6). O que vier depois de uma linha `---` aparece só na Release:

   ```bash
   git tag -a v1.0.0 -m "Bloco 1.0.0" -m "- Primeira versão"
   git push origin v1.0.0
   ```

O workflow confere a versão e se a tag está na `main`, compila, assina e cria a Release com o APK, o `versao.json` (que o app lê para avisar da atualização) e o `SHA256.txt`.

Para compilar no computador, precisa do Java 17, do SDK e do NDK do Android: `ferramentas/android.sh` e, em `app/`, `npm run tauri -- android build --apk`. No Windows, o caminho do projeto e das ferramentas não pode ter acento.

Sem tag, **Actions → APK → Run workflow** só confere se compila: o resultado não é assinado e não instala.

## 3. Aviso de manutenção

Edite `avisos.json` na `main`. O app lê ao abrir. Exemplo:

```json
[{
  "titulo": "Manutenção no SIGAA",
  "texto": "O IFC avisou que o SIGAA ficará fora do ar.",
  "previsao": "segunda, 8h",
  "inicio": "2027-03-06T18:00:00-03:00",
  "fim": "2027-03-08T08:00:00-03:00",
  "bloquearLogin": true
}]
```

Só `titulo` e `texto` são necessários. Para tirar o aviso, volte o arquivo para `[]`.
