//! Tipos y contratos independientes de la CLI y de infraestructura.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{error::Error, path::Path};

/// Huella estable del contenido tal como fue leído.
pub fn content_hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Fuente de contenido identificada; una implementación debe documentar su consistencia.
pub trait Snapshot {
    type Error: Error + Send + Sync + 'static;
    fn identity(&self) -> &SnapshotIdentity;
    fn paths(&self) -> Result<Vec<String>, Self::Error>;
    fn read(&self, path: &Path) -> Result<Vec<u8>, Self::Error>;
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotIdentity {
    pub source: String,
    pub revision: Option<String>,
    pub content_hash: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub path: String,
    pub line: usize,
    pub description: String,
}

pub mod review;

pub mod decisions;

#[derive(Debug, Clone, Default)]
pub struct ComponentFilter {
    pub query: Option<String>,
    pub kind: Option<String>,
}

pub mod evaluation;
