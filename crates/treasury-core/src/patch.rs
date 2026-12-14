//! Utilitários para DTOs de atualização parcial ("patch").
//!
//! Campos `Option<Option<T>>` distinguem "não enviado" (`None`) de "limpar" (`Some(None)`,
//! JSON `null`). Use sempre com `#[serde(default, deserialize_with = "crate::patch::double")]`.

use serde::{Deserialize, Deserializer};

pub fn double<'de, T, D>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

#[cfg(test)]
#[path = "patch_tests.rs"]
mod tests;
