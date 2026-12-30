fn main() {
    // nenhum comando é aberto à interface: só o Rust do app chama o plugin
    tauri_plugin::Builder::new(&[]).android_path("android").build();
}
