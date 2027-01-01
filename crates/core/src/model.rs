use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Opts = BTreeMap<String, String>;

/// Eroare cu un cod stabil (tradus în interfață) și un detaliu tehnic opțional.
#[derive(Debug, Clone, Serialize)]
pub struct Error {
    pub code: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn err<T>(code: &str, detail: impl ToString) -> Result<T> {
    Err(Error { code: code.into(), detail: detail.to_string() })
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error { code: "io".into(), detail: e.to_string() }
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error { code: "bad_data".into(), detail: e.to_string() }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    Pc,
    Spectrum,
    Commodore,
}

impl Section {
    pub fn as_str(self) -> &'static str {
        match self {
            Section::Pc => "pc",
            Section::Spectrum => "spectrum",
            Section::Commodore => "commodore",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Game,
    App,
}

/// Un titlu din bibliotecă. Fișierele utilizatorului nu sunt mutate și nu sunt modificate.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Title {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub year: Option<u16>,
    pub section: Section,
    pub kind: Kind,
    /// PC: dosarul titlului. ZX și Commodore: prima imagine.
    pub path: String,
    /// PC: programul care pornește, relativ la `path`.
    #[serde(default)]
    pub exe: Option<String>,
    /// Toate discurile sau fețele aceluiași set, în ordine.
    #[serde(default)]
    pub media: Vec<String>,
    /// Programe Windows instalate odată cu titlul (editor, configurare), cu căile din mașină.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<String>,
    /// Alte copii ale aceluiași titlu.
    #[serde(default)]
    pub alts: Vec<String>,
    /// PC: profilul mașinii (`486dx2-66`). ZX și Commodore: modelul (`zx48`, `c64u`).
    pub machine: String,
    #[serde(default)]
    pub opts: Opts,
    /// Motor ales de utilizator; altfel se alege automat.
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub root: Option<String>,
    /// Titlul a fost schimbat de utilizator, deci o nouă scanare nu îl rescrie.
    #[serde(default)]
    pub edited: bool,
    #[serde(default)]
    pub added: u64,
    #[serde(default)]
    pub played: u64,
    #[serde(default)]
    pub plays: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Root {
    pub path: String,
    pub spectrum: bool,
    pub commodore: bool,
    pub pc: bool,
}

/// O mașină Windows pregătită (86Box sau QEMU).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinVm {
    pub version: String,
    /// `86box` sau `qemu`.
    pub engine: String,
    pub path: String,
    /// Mașina exista deja și a fost doar atașată.
    #[serde(default)]
    pub attached: bool,
    #[serde(default)]
    pub iso: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: String,
    pub theme: String,
    /// `auto`, `tiles` sau `list`.
    pub layout: String,
    pub fullscreen: bool,
    /// Căi alese de utilizator pentru motoare.
    pub engines: BTreeMap<String, String>,
    pub dos_folder: Option<String>,
    pub dos_preset: String,
    pub ue2_firmware: Option<String>,
    pub vms: Vec<WinVm>,
    pub roots: Vec<Root>,
    /// Coperți, descrieri și manuale de pe internet; se trimite numai numele titlului.
    pub online: bool,
    /// `anthropic` sau `openai` (Ollama, LM Studio și alte servere compatibile).
    pub ai_provider: String,
    pub ai_url: String,
    pub ai_model: String,
    /// Jocurile noastre puse deja pe raft o dată.
    pub gifts: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: String::new(),
            theme: "dark".into(),
            layout: "auto".into(),
            fullscreen: true,
            engines: BTreeMap::new(),
            dos_folder: None,
            dos_preset: "486dx2-66".into(),
            ue2_firmware: None,
            vms: vec![],
            roots: vec![],
            online: true,
            ai_provider: "openai".into(),
            ai_url: "http://127.0.0.1:11434/v1".into(),
            ai_model: String::new(),
            gifts: vec![],
        }
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// FNV-1a pe 64 de biți: id-uri stabile între scanări.
pub fn hash_id(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}
