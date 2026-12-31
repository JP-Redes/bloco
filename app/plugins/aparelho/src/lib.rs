//! Ponte para o Kotlin. No computador (só desenvolvimento) há um substituto simples: a senha fica apenas na memória.
use nucleo::Cofre;
use serde::{Deserialize, Serialize};
use sigaa::contrato::Lembrete;
use sigaa::erro::{Erro, Resultado, TipoErro};
use std::path::Path;
use std::sync::Arc;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

/// Pastas e versão que a verificação com o app fechado precisa.
#[derive(Debug, Clone, Serialize)]
pub struct SegundoPlano {
    pub ligar: bool,
    pub pasta: String,
    pub cache: String,
    pub versao: String,
}

#[derive(Default, Deserialize)]
#[allow(dead_code)]
struct Resposta {
    #[serde(default)]
    valor: Option<String>,
    #[serde(default)]
    ok: bool,
}

fn erro(m: &str) -> Erro {
    Erro::novo(TipoErro::Outro, m)
}

#[cfg(target_os = "android")]
mod sistema {
    use super::*;
    use serde_json::{Value, json};
    use tauri::plugin::PluginHandle;

    pub struct Aparelho<R: Runtime>(pub PluginHandle<R>);
    impl<R: Runtime> Aparelho<R> {
        fn chamar(&self, metodo: &str, args: Value, falha: &str) -> Resultado<Resposta> {
            // o erro do Android não vai para a tela nem para log: pode citar caminhos
            self.0.run_mobile_plugin::<Resposta>(metodo, args).map_err(|_| erro(falha))
        }
        pub fn abrir(&self, p: &Path, mime: &str) -> Resultado<()> {
            let a = json!({ "caminho": p, "mime": mime });
            self.chamar("abrir", a, "Nenhum aplicativo do celular abre este arquivo.").map(drop)
        }
        pub fn compartilhar(&self, p: &Path, mime: &str) -> Resultado<()> {
            self.chamar("compartilhar", json!({ "caminho": p, "mime": mime }), "Não foi possível compartilhar.")
                .map(drop)
        }
        pub fn abrir_link(&self, url: &str) -> Resultado<()> {
            self.chamar("abrirLink", json!({ "url": url }), "Nenhum navegador para abrir o link.").map(drop)
        }
        pub fn imprimir(&self, html: &str, nome: &str) -> Resultado<()> {
            self.chamar("imprimir", json!({ "html": html, "nome": nome }), "Não foi possível gerar o documento.")
                .map(drop)
        }
        pub fn permitir_avisos(&self) -> Resultado<bool> {
            self.chamar("permitirAvisos", json!({}), "Não foi possível pedir a permissão.").map(|r| r.ok)
        }
        pub fn agendar(&self, l: &[Lembrete]) -> Resultado<()> {
            self.chamar("agendar", json!({ "lembretes": l }), "Não foi possível agendar os avisos.").map(drop)
        }
        /// Tira da barra as notificações já mostradas e cancela as agendadas.
        pub fn limpar_avisos(&self) -> Resultado<()> {
            self.chamar("limparAvisos", json!({}), "Não foi possível limpar os avisos.").map(drop)
        }
        pub fn segundo_plano(&self, s: &SegundoPlano) -> Resultado<()> {
            self.chamar("segundoPlano", json!(s), "Não foi possível ligar a verificação.").map(drop)
        }
        pub fn tema(&self, claro: bool) -> Resultado<()> {
            self.chamar("tema", json!({ "claro": claro }), "").map(drop)
        }
    }
    impl<R: Runtime> Cofre for Aparelho<R> {
        fn guardar(&self, v: &str) -> Resultado<()> {
            self.chamar("cofreGuardar", json!({ "valor": v }), "Não foi possível salvar a senha neste celular.")
                .map(drop)
        }
        fn ler(&self) -> Resultado<Option<String>> {
            self.chamar("cofreLer", json!({}), "Não foi possível ler a senha salva.").map(|r| r.valor)
        }
        fn apagar(&self) -> Resultado<()> {
            self.chamar("cofreApagar", json!({}), "Não foi possível apagar a senha salva.").map(drop)
        }
    }
}

#[cfg(not(target_os = "android"))]
mod sistema {
    use super::*;
    use std::marker::PhantomData;
    use std::sync::Mutex;

    pub struct Aparelho<R: Runtime>(pub Mutex<Option<String>>, pub PhantomData<fn() -> R>);
    impl<R: Runtime> Aparelho<R> {
        pub fn abrir(&self, p: &Path, _mime: &str) -> Resultado<()> {
            tauri_plugin_opener::open_path(p, None::<&str>).map_err(|_| erro("Não foi possível abrir o arquivo."))
        }
        pub fn compartilhar(&self, p: &Path, _mime: &str) -> Resultado<()> {
            tauri_plugin_opener::reveal_item_in_dir(p).map_err(|_| erro("Não foi possível mostrar o arquivo."))
        }
        pub fn abrir_link(&self, url: &str) -> Resultado<()> {
            tauri_plugin_opener::open_url(url, None::<&str>).map_err(|_| erro("Não foi possível abrir o link."))
        }
        pub fn imprimir(&self, _html: &str, _nome: &str) -> Resultado<()> {
            Err(erro("Só funciona no celular."))
        }
        pub fn permitir_avisos(&self) -> Resultado<bool> {
            Ok(false)
        }
        pub fn agendar(&self, _l: &[Lembrete]) -> Resultado<()> {
            Ok(())
        }
        pub fn limpar_avisos(&self) -> Resultado<()> {
            Ok(())
        }
        pub fn segundo_plano(&self, _s: &SegundoPlano) -> Resultado<()> {
            Ok(())
        }
        pub fn tema(&self, _claro: bool) -> Resultado<()> {
            Ok(())
        }
    }
    impl<R: Runtime> Cofre for Aparelho<R> {
        fn guardar(&self, v: &str) -> Resultado<()> {
            *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(v.into());
            Ok(())
        }
        fn ler(&self) -> Resultado<Option<String>> {
            Ok(self.0.lock().unwrap_or_else(|e| e.into_inner()).clone())
        }
        fn apagar(&self) -> Resultado<()> {
            *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
            Ok(())
        }
    }
}
pub use sistema::Aparelho;

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("aparelho")
        .setup(|app, _api| {
            #[cfg(target_os = "android")]
            let a = Aparelho(_api.register_android_plugin("me.jpdev.bloco.aparelho", "AparelhoPlugin")?);
            #[cfg(not(target_os = "android"))]
            let a = Aparelho::<R>(Default::default(), std::marker::PhantomData);
            app.manage(Arc::new(a));
            Ok(())
        })
        .build()
}
