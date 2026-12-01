//! Tipos compartidos entre la interfaz y el hilo de correo, y la configuración guardada en disco.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const APP_NAME: &str = "COFI Correo";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Security {
    /// TLS desde el primer byte (IMAP 993, SMTP 465).
    #[default]
    Tls,
    /// Conexión en claro que pasa a TLS (IMAP 143, SMTP 587).
    StartTls,
    /// Sin cifrar. Solo para servidores de prueba en la propia máquina.
    None,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Account {
    pub name: String,
    pub email: String,
    pub user: String,
    pub imap_host: String,
    pub imap_port: u16,
    pub imap_security: Security,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_security: Security,
    /// Grupo bajo el que aparece la cuenta en el panel (por ejemplo, la empresa). Vacío: suelta.
    #[serde(default)]
    pub group: String,
    /// La firma propia (texto o HTML, según `signature_kind`).
    #[serde(default)]
    pub signature: String,
    /// El cargo de la persona, para la firma de COFI.
    #[serde(default)]
    pub role: String,
    /// Qué firma se usa. Sin elegir: la de COFI, salvo que ya hubiera una firma de texto escrita.
    #[serde(default)]
    pub signature_kind: Option<SignatureKind>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignatureKind {
    /// La firma corporativa, generada con el nombre, el cargo y el correo de la cuenta.
    Cofi,
    Text,
    Html,
    None,
}

/// Una imagen incrustada en el HTML de un mensaje (`cid:`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inline {
    pub cid: String,
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// La firma de un mensaje: en HTML, en texto y con sus imágenes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Signature {
    pub html: String,
    pub plain: String,
    pub inline: Vec<Inline>,
}

impl Default for Account {
    fn default() -> Self {
        Self {
            name: String::new(),
            email: String::new(),
            user: String::new(),
            imap_host: String::new(),
            imap_port: 993,
            imap_security: Security::Tls,
            smtp_host: String::new(),
            smtp_port: 465,
            smtp_security: Security::Tls,
            group: String::new(),
            signature: String::new(),
            role: String::new(),
            signature_kind: None,
        }
    }
}

impl Account {
    pub fn signature_kind(&self) -> SignatureKind {
        self.signature_kind.unwrap_or(if self.signature.trim().is_empty() { SignatureKind::Cofi } else { SignatureKind::Text })
    }

    pub fn is_complete(&self) -> bool {
        !self.email.trim().is_empty() && !self.user.trim().is_empty() && !self.imap_host.trim().is_empty() && !self.smtp_host.trim().is_empty()
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    Es,
    En,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Config {
    #[serde(default)]
    pub accounts: Vec<Account>,
    /// La cuenta única de la versión 0.1; al cargar pasa a `accounts` y ya no se vuelve a escribir.
    #[serde(default, skip_serializing)]
    account: Option<Account>,
    #[serde(default)]
    pub lang: Lang,
    /// No cargar las imágenes remotas de los mensajes hasta que se pidan.
    #[serde(default)]
    pub block_remote: bool,
    /// Sin sonido al llegar correo nuevo.
    #[serde(default)]
    pub mute: bool,
}

fn config_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join(APP_NAME).join("config.json"))
}

impl Config {
    pub fn load() -> Self {
        let bytes = config_path().and_then(|p| std::fs::read(p).ok());
        bytes.map(|b| Self::parse(&b)).unwrap_or_default()
    }

    pub fn parse(json: &[u8]) -> Self {
        let mut config: Config = serde_json::from_slice(json).unwrap_or_default();
        if let Some(old) = config.account.take() {
            if config.accounts.is_empty() {
                config.accounts.push(old);
            }
        }
        config
    }

    /// Guarda la configuración. La contraseña nunca se escribe aquí.
    pub fn save(&self) -> Result<(), String> {
        let path = config_path().ok_or("no hay carpeta de configuración")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }
}

fn contacts_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join(APP_NAME).join("contactos.json"))
}

/// El nombre del trabajador, tal como lo pidió el instalador de COFI (`COFI/usuario.txt`).
pub fn worker_name() -> Option<String> {
    let text = std::fs::read_to_string(dirs::config_dir()?.join("COFI").join("usuario.txt")).ok()?;
    let name = text.lines().next()?.trim().trim_start_matches('\u{feff}').trim();
    (!name.is_empty() && name.chars().count() <= 64 && !name.chars().any(char::is_control)).then(|| name.to_string())
}

/// Direcciones vistas en los correos, para proponerlas al escribir destinatarios.
pub fn load_contacts() -> Vec<String> {
    contacts_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save_contacts(contacts: &[String]) {
    if let (Some(path), Ok(json)) = (contacts_path(), serde_json::to_vec(contacts)) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, json);
    }
}

/// La contraseña vive en el Administrador de credenciales de Windows. En otros sistemas solo en memoria.
pub fn load_password(_email: &str) -> Option<String> {
    #[cfg(windows)]
    {
        keyring::Entry::new(APP_NAME, _email).ok()?.get_password().ok()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn store_password(_email: &str, _password: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        keyring::Entry::new(APP_NAME, _email).and_then(|e| e.set_password(_password)).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FolderKind {
    Inbox,
    Sent,
    Drafts,
    Trash,
    Junk,
    Archive,
    Other,
}

#[derive(Clone, Debug)]
pub struct Folder {
    /// Nombre tal como lo da el servidor (UTF-7 modificado); es el que se usa en las órdenes IMAP.
    pub raw: String,
    /// Nombre legible.
    pub display: String,
    pub kind: FolderKind,
}

#[derive(Clone, Debug, Default)]
pub struct Header {
    pub uid: u32,
    /// La carpeta del servidor donde está; con ella y el `uid` se identifica el mensaje.
    pub folder: String,
    pub from_name: String,
    pub from_addr: String,
    pub to: String,
    pub subject: String,
    pub timestamp: i64,
    pub seen: bool,
    pub flagged: bool,
    /// Etiquetas puestas (1 a 5); en el servidor son las palabras clave `$label1`…`$label5`.
    pub labels: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Attachment {
    pub name: String,
    pub data: Vec<u8>,
    /// Su Content-ID, si el HTML del mensaje la usa como imagen incrustada (`cid:`).
    pub cid: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Body {
    pub uid: u32,
    pub text: String,
    /// El HTML original, si el mensaje lo trae; se usa para verlo en el navegador.
    pub html: Option<String>,
    pub to: String,
    pub cc: String,
    pub reply_to: String,
    pub message_id: String,
    pub references: String,
    pub attachments: Vec<Attachment>,
}

#[derive(Clone, Debug, Default)]
pub struct Outgoing {
    pub to: String,
    pub cc: String,
    pub bcc: String,
    /// Pide al destinatario una confirmación de lectura.
    pub receipt: bool,
    /// El texto citado (respuesta o reenvío); va después de la firma.
    pub quote: String,
    /// La firma; con ella el mensaje sale también en HTML.
    pub signature: Option<Signature>,
    /// El mensaje original tal como llegó (HTML), para citarlo debajo como hace Outlook.
    pub quote_html: Option<String>,
    /// Las imágenes incrustadas del mensaje original.
    pub quote_inline: Vec<Inline>,
    pub subject: String,
    pub body: String,
    /// Lo escrito con formato (HTML del editor); `body` lleva entonces su versión en texto.
    pub body_html: Option<String>,
    pub in_reply_to: String,
    pub references: String,
    pub attachments: Vec<(String, Vec<u8>)>,
}

pub enum Cmd {
    Connect(Account, String),
    OpenFolder(String),
    FetchBody(String, u32),
    SetSeen(String, u32, bool),
    /// Marca varios mensajes de una carpeta como leídos o no leídos de una vez.
    SeenMany(String, Vec<u32>, bool),
    Delete(String, u32),
    /// Busca el texto en todas las carpetas de la cuenta, en el servidor.
    /// El segundo valor se pone a `true` para anular la búsqueda: se deja antes de la siguiente carpeta.
    Search(String, std::sync::Arc<std::sync::atomic::AtomicBool>),
    /// Pregunta cuántos mensajes sin leer hay en la bandeja de entrada.
    Unseen,
    CreateFolder(String),
    /// Guarda el mensaje en Borradores, sin enviarlo.
    SaveDraft(Box<Outgoing>),
    /// Pone o quita la etiqueta (1 a 5) de un mensaje.
    SetLabel(String, u32, u8, bool),
    /// Mueve el mensaje de una carpeta a otra.
    Move(String, u32, String),
    Send(Box<Outgoing>),
}

pub enum Event {
    Connecting,
    Connected(Vec<Folder>),
    Messages(String, Vec<Header>),
    Body(Box<Body>),
    Deleted(String, u32),
    /// Carpetas ya buscadas y total.
    SearchProgress(usize, usize),
    SearchResults(String, Vec<Header>),
    /// Mensajes sin leer en la bandeja de entrada.
    Unseen(u32),
    /// El servidor avisa de que algo cambió en la bandeja de entrada (correo nuevo, sobre todo).
    Push,
    /// Un aviso que no corta nada (por ejemplo, carpetas en las que no se pudo buscar).
    Notice(String),
    Sent,
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_account_config_from_the_first_version_becomes_the_first_account() {
        let old = br#"{"account":{"name":"Oficina","email":"oficina@example.com","user":"oficina@example.com","imap_host":"mail.example.com","imap_port":993,"imap_security":"Tls","smtp_host":"mail.example.com","smtp_port":465,"smtp_security":"Tls"},"lang":"Es"}"#;
        let config = Config::parse(old);
        assert_eq!(config.accounts.len(), 1);
        assert_eq!(config.accounts[0].email, "oficina@example.com");
        let saved = serde_json::to_vec(&config).expect("serialises");
        let again = Config::parse(&saved);
        assert_eq!(again.accounts, config.accounts, "saving and loading keeps the accounts");
        assert!(!String::from_utf8_lossy(&saved).contains("\"account\""), "the old key is not written again");
    }

    #[test]
    fn several_accounts_survive_a_save_and_load() {
        let a = Account { email: "a@example.com".into(), ..Account::default() };
        let b = Account { email: "b@example.com".into(), imap_port: 143, imap_security: Security::StartTls, ..Account::default() };
        let config = Config { accounts: vec![a, b], ..Config::default() };
        let again = Config::parse(&serde_json::to_vec(&config).expect("serialises"));
        assert_eq!(again.accounts, config.accounts);
    }
}
