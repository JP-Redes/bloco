// no Windows, sem janela de terminal atrás (só desenvolvimento)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    bloco_lib::run();
}
