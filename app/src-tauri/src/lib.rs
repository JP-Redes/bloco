//! Casca do app: recebe os pedidos da interface e repassa ao núcleo e ao aparelho. Sem regra própria.
mod comandos;
#[cfg(target_os = "android")]
mod segundo_plano;

use nucleo::{Config, Nucleo};
use std::sync::Arc;
use tauri::{Manager, Wry};
use tauri_plugin_aparelho::Aparelho;

type Ap = Arc<Aparelho<Wry>>;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_aparelho::init())
        .setup(|app| {
            let (pasta, cache) = (app.path().app_data_dir()?, app.path().app_cache_dir()?);
            let ap: Ap = app.state::<Ap>().inner().clone();
            let versao = app.package_info().version.to_string();
            let n = Nucleo::novo(Config::nova(pasta, cache, &versao), ap).map_err(|e| e.mensagem)?;
            app.manage(Arc::new(n));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            comandos::iniciar,
            comandos::entrar,
            comandos::entrar_salva,
            comandos::esquecer_senha,
            comandos::sair,
            comandos::dados,
            comandos::detalhe,
            comandos::horas,
            comandos::semestres,
            comandos::extras,
            comandos::dados_pessoais,
            comandos::foto,
            comandos::material,
            comandos::compartilhar,
            comandos::documento,
            comandos::abrir_link,
            comandos::gravar_pessoal,
            comandos::gravar_preferencias,
            comandos::situacao,
            comandos::atualizacao,
            comandos::adiar,
            comandos::novidades,
            comandos::novidades_vistas,
        ])
        .build(tauri::generate_context!())
        .expect("não foi possível abrir o app")
        .run(|_, _evento| {
            // Fechada a janela, o Tauri encerra o processo rodando a limpeza de todas as bibliotecas, e a do driver
            // gráfico aborta. Nada do app depende dela: tudo já foi gravado na hora.
            #[cfg(target_os = "android")]
            if let tauri::RunEvent::Exit = _evento {
                // SAFETY: `_exit` só termina o processo
                unsafe { libc::_exit(0) }
            }
        });
}
