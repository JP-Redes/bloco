//! Entrada da verificação com o app fechado, chamada pelo WorkManager (`Verificacao.kt`).
use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use nucleo::{Cofre, Config, Nucleo};
use sigaa::contrato::Lembrete;
use sigaa::erro::Resultado;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A senha chega decifrada pelo Kotlin e fica só na memória desta chamada.
struct NaMemoria(Mutex<Option<String>>);
impl Cofre for NaMemoria {
    fn guardar(&self, _v: &str) -> Resultado<()> {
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

fn verificar(pasta: String, cache: String, versao: String, credencial: String) -> (bool, Vec<Lembrete>) {
    let cofre = Arc::new(NaMemoria(Mutex::new(Some(credencial))));
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return (false, vec![]) };
    let c = cofre.clone();
    let avisos = rt.block_on(async move {
        let n = Nucleo::novo(Config::nova(pasta.into(), cache.into(), &versao), c).ok()?;
        // o Android encerra o trabalho aos 10 minutos
        tokio::time::timeout(Duration::from_secs(8 * 60), n.verificar()).await.ok()?.ok()
    });
    (matches!(cofre.ler(), Ok(None)), avisos.unwrap_or_default())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_me_jpdev_bloco_aparelho_Nativo_verificar<'l>(
    mut env: JNIEnv<'l>,
    _c: JClass<'l>,
    pasta: JString<'l>,
    cache: JString<'l>,
    versao: JString<'l>,
    credencial: JString<'l>,
) -> jstring {
    let mut s = |j: &JString<'l>| env.get_string(j).map(String::from).unwrap_or_default();
    let (a, b, c, d) = (s(&pasta), s(&cache), s(&versao), s(&credencial));
    let (apagar, avisos) = std::panic::catch_unwind(|| verificar(a, b, c, d)).unwrap_or_default();
    let r = serde_json::json!({ "apagar_senha": apagar, "avisos": avisos }).to_string();
    env.new_string(r).map(|x| x.into_raw()).unwrap_or(std::ptr::null_mut())
}
