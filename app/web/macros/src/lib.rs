//! `#[tauri::command]` pour la version navigateur : la fonction reste telle quelle, l'aiguillage
//! des commandes est généré par `build.rs`.
use proc_macro::TokenStream;

#[proc_macro_attribute]
pub fn command(_options: TokenStream, fonction: TokenStream) -> TokenStream {
    fonction
}
