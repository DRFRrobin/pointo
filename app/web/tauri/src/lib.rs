//! `tauri::command` ne fait rien et `tauri::State` est une simple référence : les modules de
//! l'application se compilent tels quels pour le navigateur.
pub use pointo_web_macros::command;

pub type State<'a, T> = &'a T;

pub mod ipc {
    /// Réponse binaire (contenu d'une pièce jointe) : envoyée comme tableau d'octets.
    pub struct Response(Vec<u8>);

    impl Response {
        pub fn new(octets: impl Into<Vec<u8>>) -> Self {
            Self(octets.into())
        }
    }

    impl serde::Serialize for Response {
        fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            s.serialize_bytes(&self.0)
        }
    }
}
