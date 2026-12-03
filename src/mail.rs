//! El hilo de correo: habla IMAP y SMTP y devuelve eventos a la interfaz. Nunca bloquea la ventana.

use crate::model::*;
use base64::Engine as _;
use mailparse::MailHeaderMap as _;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

/// Cuántos mensajes recientes se listan por carpeta.
const PAGE: u32 = 1000;
/// Cuántos resultados de una búsqueda en el servidor se traen por carpeta.
const SEARCH_PER_FOLDER: usize = 200;

pub fn spawn(rx: Receiver<Cmd>, tx: Sender<Event>, wake: impl Fn() + Send + Sync + 'static) {
    let wake: Wake = std::sync::Arc::new(wake);
    std::thread::spawn(move || {
        let send = |e: Event| {
            let _ = tx.send(e);
            wake();
        };
        let mut pending: Option<Cmd> = None;
        loop {
            let cmd = match pending.take() {
                Some(c) => c,
                None => match rx.recv() {
                    Ok(c) => c,
                    Err(_) => return,
                },
            };
            let Cmd::Connect(account, password) = cmd else {
                send(Event::Error("No hay conexión con el servidor.".into()));
                continue;
            };
            send(Event::Connecting);
            // Una segunda conexión se queda escuchando la bandeja de entrada mientras dure esta.
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            spawn_listener(account.clone(), password.clone(), tx.clone(), wake.clone(), stop.clone());
            let result = connect_and_serve(&account, &password, &rx, &send);
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            match result {
                Ok(next) => pending = next,
                Err(e) => send(Event::Error(e)),
            }
        }
    });
}

type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;

/// La escucha (IMAP IDLE): el servidor avisa en el momento en que cambia la bandeja de entrada. Si el
/// servidor no la admite o la conexión cae, el hilo termina y queda la comprobación periódica.
fn spawn_listener(account: Account, password: String, tx: Sender<Event>, wake: Wake, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    std::thread::spawn(move || {
        let notify = || {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                return false;
            }
            let delivered = tx.send(Event::Push).is_ok();
            wake();
            delivered
        };
        let host = account.imap_host.trim().to_string();
        let addr = (host.as_str(), account.imap_port);
        let user = account.user.trim();
        let _: Result<(), String> = (|| match account.imap_security {
            Security::Tls => {
                let tls = native_tls::TlsConnector::new().map_err(err)?;
                let session = imap::connect(addr, &host, &tls).map_err(err)?.login(user, &password).map_err(|e| err(e.0))?;
                listen(session, &notify)
            }
            Security::StartTls => {
                let tls = native_tls::TlsConnector::new().map_err(err)?;
                let session = imap::connect_starttls(addr, &host, &tls).map_err(err)?.login(user, &password).map_err(|e| err(e.0))?;
                listen(session, &notify)
            }
            Security::None => {
                let mut client = imap::Client::new(TcpStream::connect(addr).map_err(err)?);
                client.read_greeting().map_err(err)?;
                let session = client.login(user, &password).map_err(|e| err(e.0))?;
                listen(session, &notify)
            }
        })();
    });
}

fn listen<T: Read + Write + imap::extensions::idle::SetReadTimeout>(mut session: imap::Session<T>, notify: &dyn Fn() -> bool) -> Result<(), String> {
    session.select("INBOX").map_err(err)?;
    loop {
        session.idle().map_err(err)?.wait_keepalive().map_err(err)?;
        if !notify() {
            let _ = session.logout();
            return Ok(());
        }
    }
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn connect_and_serve(account: &Account, password: &str, rx: &Receiver<Cmd>, send: &dyn Fn(Event)) -> Result<Option<Cmd>, String> {
    let host = account.imap_host.trim();
    let addr = (host, account.imap_port);
    match account.imap_security {
        Security::Tls => {
            let tls = native_tls::TlsConnector::new().map_err(err)?;
            let client = imap::connect(addr, host, &tls).map_err(err)?;
            let session = client.login(account.user.trim(), password).map_err(|e| err(e.0))?;
            serve(session, account, password, rx, send)
        }
        Security::StartTls => {
            let tls = native_tls::TlsConnector::new().map_err(err)?;
            let client = imap::connect_starttls(addr, host, &tls).map_err(err)?;
            let session = client.login(account.user.trim(), password).map_err(|e| err(e.0))?;
            serve(session, account, password, rx, send)
        }
        Security::None => {
            let stream = TcpStream::connect(addr).map_err(err)?;
            let mut client = imap::Client::new(stream);
            client.read_greeting().map_err(err)?;
            let session = client.login(account.user.trim(), password).map_err(|e| err(e.0))?;
            serve(session, account, password, rx, send)
        }
    }
}

struct Conn<T: Read + Write> {
    session: imap::Session<T>,
    selected: Option<String>,
    trash: Option<String>,
    sent: Option<String>,
    drafts: Option<String>,
    all: Vec<String>,
}

impl<T: Read + Write> Conn<T> {
    fn select(&mut self, folder: &str) -> Result<u32, String> {
        self.selected = None;
        let mailbox = self.session.select(folder).map_err(err)?;
        self.selected = Some(folder.to_string());
        Ok(mailbox.exists)
    }

    fn ensure(&mut self, folder: &str) -> Result<(), String> {
        if self.selected.as_deref() != Some(folder) {
            self.select(folder)?;
        }
        Ok(())
    }

    fn folders(&mut self) -> Result<Vec<Folder>, String> {
        let names = self.session.list(Some(""), Some("*")).map_err(err)?;
        let mut out = Vec::new();
        for name in names.iter() {
            let attrs: Vec<String> = name.attributes().iter().map(|a| format!("{a:?}").to_lowercase()).collect();
            if attrs.iter().any(|a| a.contains("noselect")) {
                continue;
            }
            let raw = name.name().to_string();
            let display = decode_mutf7(&raw);
            let kind = folder_kind(&raw, &display, &attrs);
            out.push(Folder { raw, display, kind });
        }
        out.sort_by_key(|f| (kind_order(f.kind), f.display.to_lowercase()));
        self.trash = out.iter().find(|f| f.kind == FolderKind::Trash).map(|f| f.raw.clone());
        self.sent = out.iter().find(|f| f.kind == FolderKind::Sent).map(|f| f.raw.clone());
        self.all = out.iter().map(|f| f.raw.clone()).collect();
        self.drafts = out.iter().find(|f| f.kind == FolderKind::Drafts).map(|f| f.raw.clone());
        Ok(out)
    }

    fn headers(&mut self, folder: &str) -> Result<Vec<Header>, String> {
        let exists = self.select(folder)?;
        if exists == 0 {
            return Ok(Vec::new());
        }
        let first = exists.saturating_sub(PAGE - 1).max(1);
        let fetched = self.session.fetch(format!("{first}:{exists}"), "(UID FLAGS BODY.PEEK[HEADER])").map_err(err)?;
        let mut out: Vec<Header> = fetched.iter().filter_map(|f| to_header(f, folder)).collect();
        out.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then(b.uid.cmp(&a.uid)));
        Ok(out)
    }

    /// Busca `query` en el servidor, carpeta por carpeta, avisando del avance. Una carpeta que falla
    /// se salta: la búsqueda da lo que encuentra en las demás.
    fn search(&mut self, query: &str, cancel: &std::sync::atomic::AtomicBool, send: &dyn Fn(Event)) -> Result<Vec<Header>, String> {
        let folders = self.all.clone();
        let terms = search_terms(query);
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        for (i, folder) in folders.iter().enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Ok(out);
            }
            send(Event::SearchProgress(i, folders.len()));
            if let Err(e) = self.select(folder) {
                failed.push(format!("{} ({e})", decode_mutf7(folder)));
                continue;
            }
            // TEXT busca en cabeceras y cuerpo. Si el servidor rechaza una forma, se prueba la siguiente;
            // la última mira solo asunto, remitente y destinatario.
            let mut attempts = vec![format!("CHARSET UTF-8 {}", search_criteria(&terms, false))];
            if query.is_ascii() {
                attempts.push(search_criteria(&terms, false));
                attempts.push(search_criteria(&terms, true));
            }
            let mut found = None;
            let mut last_error = String::new();
            for attempt in attempts {
                match self.session.uid_search(attempt) {
                    Ok(uids) => {
                        found = Some(uids);
                        break;
                    }
                    Err(e) => last_error = err(e),
                }
            }
            let Some(found) = found else {
                failed.push(format!("{} ({last_error})", decode_mutf7(folder)));
                continue;
            };
            let mut uids: Vec<u32> = found.into_iter().collect();
            uids.sort_unstable_by(|a, b| b.cmp(a));
            uids.truncate(SEARCH_PER_FOLDER);
            if uids.is_empty() {
                continue;
            }
            let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            match self.session.uid_fetch(set, "(UID FLAGS BODY.PEEK[HEADER])") {
                Ok(fetched) => out.extend(fetched.iter().filter_map(|f| to_header(f, folder))),
                Err(e) => failed.push(format!("{} ({e})", decode_mutf7(folder))),
            }
        }
        if !failed.is_empty() {
            send(Event::Notice(format!("No se pudo buscar en: {}", failed.join("; "))));
        }
        send(Event::SearchProgress(folders.len(), folders.len()));
        out.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then(b.uid.cmp(&a.uid)));
        Ok(out)
    }

    fn body(&mut self, folder: &str, uid: u32) -> Result<Body, String> {
        self.ensure(folder)?;
        let fetched = self.session.uid_fetch(uid.to_string(), "BODY[]").map_err(err)?;
        let raw = fetched.iter().find_map(|f| f.body()).ok_or("El servidor no devolvió el mensaje.")?;
        let mut body = parse_body(raw)?;
        body.uid = uid;
        Ok(body)
    }

    fn set_seen(&mut self, folder: &str, uid: u32, seen: bool) -> Result<(), String> {
        self.ensure(folder)?;
        let op = if seen { "+FLAGS (\\Seen)" } else { "-FLAGS (\\Seen)" };
        self.session.uid_store(uid.to_string(), op).map_err(err)?;
        Ok(())
    }

    fn move_to(&mut self, folder: &str, uid: u32, dest: &str) -> Result<(), String> {
        self.ensure(folder)?;
        let uid = uid.to_string();
        if self.session.uid_mv(&uid, dest).is_ok() {
            return Ok(());
        }
        // Servidores sin MOVE: copiar, marcar borrado y purgar.
        self.session.uid_copy(&uid, dest).map_err(err)?;
        self.session.uid_store(&uid, "+FLAGS (\\Deleted)").map_err(err)?;
        self.session.expunge().map_err(err)?;
        Ok(())
    }

    fn set_label(&mut self, folder: &str, uid: u32, label: u8, on: bool) -> Result<(), String> {
        self.ensure(folder)?;
        let op = format!("{}FLAGS ($label{})", if on { '+' } else { '-' }, label.clamp(1, 5));
        self.session.uid_store(uid.to_string(), op).map_err(err)?;
        Ok(())
    }

    fn save_draft(&mut self, account: &Account, out: &Outgoing) -> Result<(), String> {
        let drafts = self.drafts.clone().ok_or("Esta cuenta no tiene carpeta de borradores.")?;
        self.session.append_with_flags(&drafts, draft_text(account, out), &[imap::types::Flag::Draft, imap::types::Flag::Seen]).map_err(err)?;
        Ok(())
    }

    fn set_seen_many(&mut self, folder: &str, uids: &[u32], seen: bool) -> Result<(), String> {
        self.ensure(folder)?;
        let op = if seen { "+FLAGS (\\Seen)" } else { "-FLAGS (\\Seen)" };
        // En tandas, para no pasar del largo de línea que admite el servidor.
        for chunk in uids.chunks(200) {
            let set = chunk.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            self.session.uid_store(set, op).map_err(err)?;
        }
        Ok(())
    }

    /// Mueve a la papelera; dentro de la papelera (o si no hay), borra de verdad.
    fn delete(&mut self, folder: &str, uid: u32) -> Result<(), String> {
        self.ensure(folder)?;
        let uid = uid.to_string();
        if let Some(trash) = self.trash.clone().filter(|t| t != folder) {
            if self.session.uid_mv(&uid, &trash).is_ok() {
                return Ok(());
            }
            self.session.uid_copy(&uid, &trash).map_err(err)?;
        }
        self.session.uid_store(&uid, "+FLAGS (\\Deleted)").map_err(err)?;
        self.session.expunge().map_err(err)?;
        Ok(())
    }
}

fn serve<T: Read + Write>(session: imap::Session<T>, account: &Account, password: &str, rx: &Receiver<Cmd>, send: &dyn Fn(Event)) -> Result<Option<Cmd>, String> {
    let mut conn = Conn { session, selected: None, trash: None, sent: None, drafts: None, all: Vec::new() };
    send(Event::Connected(conn.folders()?));
    loop {
        let cmd = match rx.recv_timeout(Duration::from_secs(120)) {
            Ok(c) => c,
            Err(RecvTimeoutError::Timeout) => {
                // Mantiene viva la sesión; si el servidor la cerró, se avisa y se sale.
                conn.session.noop().map_err(|e| format!("Se perdió la conexión: {e}"))?;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => {
                let _ = conn.session.logout();
                return Ok(None);
            }
        };
        let result = match cmd {
            Cmd::Connect(..) => {
                let _ = conn.session.logout();
                return Ok(Some(cmd));
            }
            Cmd::OpenFolder(folder) => conn.headers(&folder).map(|h| Event::Messages(folder, h)),
            Cmd::FetchBody(folder, uid) => conn.body(&folder, uid).map(|b| Event::Body(Box::new(b))),
            Cmd::SetSeen(folder, uid, seen) => match conn.set_seen(&folder, uid, seen) {
                Ok(()) => continue,
                Err(e) => Err(e),
            },
            Cmd::SetLabel(folder, uid, label, on) => match conn.set_label(&folder, uid, label, on) {
                Ok(()) => continue,
                Err(e) => Err(e),
            },
            Cmd::CreateFolder(name) => conn.session.create(encode_mutf7(name.trim())).map_err(err).and_then(|()| conn.folders()).map(Event::Connected),
            Cmd::SaveDraft(out) => conn.save_draft(account, &out).map(|()| Event::Notice("Borrador guardado.".into())),
            Cmd::SeenMany(folder, uids, seen) => match conn.set_seen_many(&folder, &uids, seen) {
                Ok(()) => continue,
                Err(e) => Err(e),
            },
            Cmd::Delete(folder, uid) => conn.delete(&folder, uid).map(|()| Event::Deleted(folder, uid)),
            Cmd::Move(folder, uid, dest) => conn.move_to(&folder, uid, &dest).map(|()| Event::Deleted(folder, uid)),
            Cmd::Unseen => match conn.session.status("INBOX", "(UNSEEN)") {
                Ok(mailbox) => Ok(Event::Unseen(mailbox.unseen.unwrap_or(0))),
                // Es una consulta periódica: si falla, se calla y se repite en la siguiente vuelta.
                Err(_) => continue,
            },
            Cmd::Search(query, cancel) => conn.search(&query, &cancel, send).map(|list| Event::SearchResults(query, list)),
            Cmd::Send(out) => send_mail(account, password, &out).map(|bytes| {
                // Copia en Enviados. Si falla, el correo ya salió: no se trata como error de envío.
                if let Some(sent) = conn.sent.clone() {
                    let _ = conn.session.append_with_flags(&sent, &bytes, &[imap::types::Flag::Seen]);
                }
                Event::Sent
            }),
        };
        match result {
            Ok(event) => send(event),
            Err(e) => send(Event::Error(e)),
        }
    }
}

fn to_header(f: &imap::types::Fetch, folder: &str) -> Option<Header> {
    let mut h = f.header().map(parse_header).unwrap_or_default();
    h.uid = f.uid?;
    h.folder = folder.to_string();
    h.seen = f.flags().iter().any(|x| matches!(x, imap::types::Flag::Seen));
    h.flagged = f.flags().iter().any(|x| matches!(x, imap::types::Flag::Flagged));
    for flag in f.flags() {
        if let imap::types::Flag::Custom(word) = flag {
            if let Some(n) = word.to_lowercase().strip_prefix("$label").and_then(|d| d.parse::<u8>().ok()).filter(|n| (1..=5).contains(n)) {
                h.labels.push(n);
            }
        }
    }
    Some(h)
}

/// Quita los caracteres invisibles con que los boletines rellenan el texto (se verían como cuadros)
/// y deja como mucho una línea en blanco seguida.
pub fn clean_text(text: &str) -> String {
    let filler = |c: char| matches!(c, '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2800}' | '\u{3164}' | '\u{FEFF}' | '\u{FFA0}');
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.replace("\r\n", "\n").lines() {
        let line: String = line.chars().filter(|c| !filler(*c)).map(|c| if c == '\u{00A0}' { ' ' } else { c }).collect();
        let line = line.trim_end();
        blank = if line.trim().is_empty() { blank + 1 } else { 0 };
        if blank <= 1 {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim_end().to_string()
}

fn kind_order(kind: FolderKind) -> u8 {
    match kind {
        FolderKind::Inbox => 0,
        FolderKind::Drafts => 1,
        FolderKind::Sent => 2,
        FolderKind::Archive => 3,
        FolderKind::Junk => 4,
        FolderKind::Trash => 5,
        FolderKind::Other => 6,
    }
}

pub fn folder_kind(raw: &str, display: &str, attrs: &[String]) -> FolderKind {
    let has = |needle: &str| attrs.iter().any(|a| a.contains(needle));
    if raw.eq_ignore_ascii_case("INBOX") {
        return FolderKind::Inbox;
    }
    if has("sent") {
        return FolderKind::Sent;
    }
    if has("trash") {
        return FolderKind::Trash;
    }
    if has("drafts") {
        return FolderKind::Drafts;
    }
    if has("junk") {
        return FolderKind::Junk;
    }
    if has("archive") {
        return FolderKind::Archive;
    }
    // Sin atributos de uso especial: se deduce del último tramo del nombre.
    let leaf = display.rsplit(['/', '.']).next().unwrap_or(display).to_lowercase();
    match leaf.as_str() {
        "sent" | "sent items" | "sent messages" | "enviados" | "elementos enviados" => FolderKind::Sent,
        "trash" | "deleted" | "deleted items" | "deleted messages" | "papelera" | "elementos eliminados" => FolderKind::Trash,
        "drafts" | "borradores" => FolderKind::Drafts,
        "junk" | "spam" | "correo no deseado" => FolderKind::Junk,
        "archive" | "archivo" | "archivados" => FolderKind::Archive,
        _ => FolderKind::Other,
    }
}

/// El inverso de [`decode_mutf7`]: un nombre legible pasa a como lo espera el servidor.
pub fn encode_mutf7(input: &str) -> String {
    let mut out = String::new();
    let mut run: Vec<u16> = Vec::new();
    let flush = |run: &mut Vec<u16>, out: &mut String| {
        if !run.is_empty() {
            let bytes: Vec<u8> = run.iter().flat_map(|u| u.to_be_bytes()).collect();
            out.push('&');
            out.push_str(&base64::engine::general_purpose::STANDARD_NO_PAD.encode(bytes).replace('/', ","));
            out.push('-');
            run.clear();
        }
    };
    for c in input.chars() {
        if (' '..='~').contains(&c) {
            flush(&mut run, &mut out);
            if c == '&' {
                out.push_str("&-");
            } else {
                out.push(c);
            }
        } else {
            let mut units = [0u16; 2];
            run.extend_from_slice(c.encode_utf16(&mut units));
        }
    }
    flush(&mut run, &mut out);
    out
}

/// El texto de un borrador tal como se guarda en la carpeta de borradores: cabeceras y texto, sin adjuntos.
pub fn draft_text(account: &Account, out: &Outgoing) -> Vec<u8> {
    let word = |s: &str| if s.is_ascii() { s.to_string() } else { format!("=?UTF-8?B?{}?=", base64::engine::general_purpose::STANDARD.encode(s)) };
    let mut text = format!("From: {}\r\n", account.email.trim());
    for (name, value) in [("To", &out.to), ("Cc", &out.cc), ("Bcc", &out.bcc)] {
        if !value.trim().is_empty() {
            text.push_str(&format!("{name}: {}\r\n", value.trim().trim_end_matches(',')));
        }
    }
    text.push_str(&format!("Subject: {}\r\nDate: {}\r\n", word(out.subject.trim()), chrono::Local::now().to_rfc2822()));
    if let Some(html) = &out.body_html {
        // Con formato: el borrador se guarda en HTML, en base64 para no pasar de la longitud de línea.
        let mut html = html.clone();
        if !out.quote.trim().is_empty() {
            html.push_str(&format!("<blockquote>{}</blockquote>", plain_to_html(out.quote.trim())));
        }
        text.push_str("MIME-Version: 1.0\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n");
        let encoded = base64::engine::general_purpose::STANDARD.encode(html);
        for chunk in encoded.as_bytes().chunks(76) {
            text.push_str(std::str::from_utf8(chunk).unwrap_or_default());
            text.push_str("\r\n");
        }
        return text.into_bytes();
    }
    text.push_str("MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 8bit\r\n\r\n");
    let body = if out.quote.trim().is_empty() { out.body.clone() } else { format!("{}\n\n{}", out.body.trim_end(), out.quote.trim()) };
    text.push_str(&body.replace("\r\n", "\n").replace('\n', "\r\n"));
    text.into_bytes()
}

/// Cabecera con la que se pide la confirmación de lectura.
#[derive(Clone)]
struct DispositionNotificationTo(String);

impl lettre::message::header::Header for DispositionNotificationTo {
    fn name() -> lettre::message::header::HeaderName {
        lettre::message::header::HeaderName::new_from_ascii_str("Disposition-Notification-To")
    }

    fn parse(s: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self(s.to_string()))
    }

    fn display(&self) -> lettre::message::header::HeaderValue {
        lettre::message::header::HeaderValue::new(Self::name(), self.0.clone())
    }
}

/// Nombres de carpeta IMAP: UTF-7 modificado (RFC 3501, 5.1.3).
pub fn decode_mutf7(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('-') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let chunk = &after[..end];
        if chunk.is_empty() {
            out.push('&');
        } else {
            let b64 = chunk.replace(',', "/");
            match base64::engine::general_purpose::STANDARD_NO_PAD.decode(b64) {
                Ok(bytes) => {
                    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                    out.push_str(&String::from_utf16_lossy(&units));
                }
                Err(_) => out.push_str(&rest[start..start + end + 2]),
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn addr_list(value: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(list) = mailparse::addrparse(value) {
        for a in list.iter() {
            match a {
                mailparse::MailAddr::Single(s) => out.push((s.display_name.clone().unwrap_or_default(), s.addr.clone())),
                mailparse::MailAddr::Group(g) => {
                    for s in &g.addrs {
                        out.push((s.display_name.clone().unwrap_or_default(), s.addr.clone()));
                    }
                }
            }
        }
    }
    out
}

fn join_addrs(value: &str) -> String {
    addr_list(value).into_iter().map(|(_, addr)| addr).collect::<Vec<_>>().join(", ")
}

pub fn parse_header(raw: &[u8]) -> Header {
    let Ok((headers, _)) = mailparse::parse_headers(raw) else {
        return Header::default();
    };
    let get = |name: &str| headers.get_first_value(name).unwrap_or_default();
    let from = addr_list(&get("From")).into_iter().next().unwrap_or_default();
    Header {
        uid: 0,
        folder: String::new(),
        from_name: if from.0.is_empty() { from.1.clone() } else { from.0 },
        from_addr: from.1,
        to: join_addrs(&get("To")),
        subject: get("Subject"),
        timestamp: mailparse::dateparse(&get("Date")).unwrap_or(0),
        seen: false,
        flagged: false,
        labels: Vec::new(),
    }
}

fn collect_parts(part: &mailparse::ParsedMail, plain: &mut Option<String>, html: &mut Option<String>, attachments: &mut Vec<Attachment>) {
    let disposition = part.get_content_disposition();
    let filename = disposition.params.get("filename").cloned().or_else(|| part.ctype.params.get("name").cloned());
    let is_attachment = matches!(disposition.disposition, mailparse::DispositionType::Attachment);
    let mime = part.ctype.mimetype.to_lowercase();
    if mime.starts_with("multipart/") {
        for sub in &part.subparts {
            collect_parts(sub, plain, html, attachments);
        }
    } else if is_attachment || mime.starts_with("image/") || (filename.is_some() && !mime.starts_with("text/")) {
        if let Ok(data) = part.get_body_raw() {
            let cid = part.headers.get_first_value("Content-ID").map(|c| c.trim().trim_start_matches('<').trim_end_matches('>').to_string()).filter(|c| !c.is_empty());
            // Una imagen incrustada sin nombre toma uno de su tipo, para poder mostrarla y guardarla.
            let name = filename.unwrap_or_else(|| if mime.starts_with("image/") { format!("imagen.{}", mime.trim_start_matches("image/").replace("jpeg", "jpg")) } else { "adjunto".into() });
            attachments.push(Attachment { name, data, cid });
        }
    } else if mime == "text/plain" && plain.is_none() {
        *plain = part.get_body().ok();
    } else if mime == "text/html" && html.is_none() {
        *html = part.get_body().ok();
    }
}

pub fn parse_body(raw: &[u8]) -> Result<Body, String> {
    let mail = mailparse::parse_mail(raw).map_err(err)?;
    let get = |name: &str| mail.headers.get_first_value(name).unwrap_or_default();
    let (mut plain, mut html, mut attachments) = (None, None, Vec::new());
    collect_parts(&mail, &mut plain, &mut html, &mut attachments);
    let html_source = html.clone().filter(|h| !h.trim().is_empty());
    // Hay quien manda HTML en la parte de texto: se pasa a texto igual que la parte HTML.
    let plain = plain.map(|p| if looks_like_html(&p) { html2text::from_read(p.as_bytes(), 100) } else { p });
    let text = match (plain, html) {
        (Some(p), _) if !p.trim().is_empty() => p,
        (_, Some(h)) => html2text::from_read(h.as_bytes(), 100),
        (Some(p), None) => p,
        (None, None) => String::new(),
    };
    Ok(Body {
        uid: 0,
        text: clean_text(&text),
        html: html_source,
        to: join_addrs(&get("To")),
        cc: join_addrs(&get("Cc")),
        reply_to: join_addrs(&get("Reply-To")),
        message_id: get("Message-ID"),
        references: get("References"),
        attachments,
    })
}

fn looks_like_html(text: &str) -> bool {
    let start = text.trim_start().to_lowercase();
    start.starts_with("<!doctype") || start.starts_with("<html") || start.starts_with("<meta") || start.starts_with("<div") || start.starts_with("<p>") || start.starts_with("<p ") || start.starts_with("<table") || text.matches("</").count() >= 3
}

/// La página que muestra el visor: el HTML del mensaje con sus imágenes incrustadas resueltas y una
/// política que solo deja estilos e imágenes (las remotas, solo si se piden). Sin HTML, no hay página.
pub fn html_view(body: &Body, remote_images: bool) -> Option<String> {
    let mut html = body.html.clone()?;
    for a in &body.attachments {
        let Some(cid) = &a.cid else { continue };
        let lower = a.name.to_lowercase();
        let mime = if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
            "image/jpeg"
        } else if lower.ends_with(".gif") {
            "image/gif"
        } else if lower.ends_with(".webp") {
            "image/webp"
        } else if lower.ends_with(".svg") {
            // Un SVG puede llevar scripts; no se incrusta.
            continue;
        } else {
            "image/png"
        };
        let uri = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&a.data));
        html = html.replace(&format!("cid:{cid}"), &uri);
    }
    let images = if remote_images { "img-src data: https: http:" } else { "img-src data:" };
    Some(format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; font-src data:; {images}\"><meta name=\"color-scheme\" content=\"only light\"><base target=\"_blank\"><style>html{{color-scheme:only light;background:#fff;color:#000}}body{{font-family:'Segoe UI',sans-serif;font-size:14px;margin:12px;overflow-wrap:anywhere}}img{{max-width:100%;height:auto}}</style></head><body>{html}</body></html>"
    ))
}

fn mailboxes(list: &str) -> Result<Vec<lettre::message::Mailbox>, String> {
    list.split([',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<lettre::message::Mailbox>().map_err(|_| format!("Dirección no válida: {s}")))
        .collect()
}

/// Construye el mensaje tal como saldrá por SMTP.
pub fn build_message(account: &Account, out: &Outgoing) -> Result<lettre::Message, String> {
    use lettre::message::{header::ContentType, Attachment as Part, Mailbox, MultiPart, SinglePart};
    let from_addr = account.email.trim().parse::<lettre::Address>().map_err(|_| "La dirección de la cuenta no es válida.".to_string())?;
    let name = Some(account.name.trim().to_string()).filter(|n| !n.is_empty());
    let to = mailboxes(&out.to)?;
    if to.is_empty() {
        return Err("Falta el destinatario.".into());
    }
    let mut builder = lettre::Message::builder().from(Mailbox::new(name, from_addr)).subject(out.subject.clone());
    for m in to {
        builder = builder.to(m);
    }
    for m in mailboxes(&out.cc)? {
        builder = builder.cc(m);
    }
    for m in mailboxes(&out.bcc)? {
        builder = builder.bcc(m);
    }
    if out.receipt {
        builder = builder.header(DispositionNotificationTo(format!("<{}>", account.email.trim())));
    }
    if !out.in_reply_to.is_empty() {
        builder = builder.in_reply_to(out.in_reply_to.clone());
        let refs = if out.references.is_empty() { out.in_reply_to.clone() } else { format!("{} {}", out.references, out.in_reply_to) };
        builder = builder.references(refs);
    }
    // Las imágenes puestas en el texto viajan incrustadas, no como datos dentro del HTML.
    let with_images;
    let out = match &out.body_html {
        Some(html) => {
            let (html, images) = extract_inline(html);
            let mut copy = out.clone();
            copy.body_html = Some(html);
            copy.quote_inline.extend(images);
            with_images = copy;
            &with_images
        }
        None => out,
    };
    let plain = plain_text(out);
    let octet = ContentType::parse("application/octet-stream").map_err(err)?;
    let no_signature = Signature::default();
    let formatted = out.quote_html.is_some() || out.body_html.is_some();
    let signature = out.signature.as_ref().or(formatted.then_some(&no_signature));
    let Some(signature) = signature else {
        // Sin firma ni original con formato: solo texto.
        if out.attachments.is_empty() {
            return builder.header(ContentType::TEXT_PLAIN).body(plain).map_err(err);
        }
        let mut parts = MultiPart::mixed().singlepart(SinglePart::plain(plain));
        for (name, data) in &out.attachments {
            parts = parts.singlepart(Part::new(name.clone()).body(data.clone(), octet.clone()));
        }
        return builder.multipart(parts).map_err(err);
    };
    // Con firma: texto y HTML como alternativas, las imágenes de la firma incrustadas y, fuera, los adjuntos.
    let alternative = MultiPart::alternative().singlepart(SinglePart::plain(plain)).singlepart(SinglePart::html(html_text(out, signature)));
    let images: Vec<&Inline> = signature.inline.iter().chain(out.quote_inline.iter()).collect();
    let mut content = if images.is_empty() {
        alternative
    } else {
        let mut related = MultiPart::related().multipart(alternative);
        for image in images {
            related = related.singlepart(Part::new_inline(image.cid.clone()).body(image.data.clone(), ContentType::parse(&image.mime).map_err(err)?));
        }
        related
    };
    if !out.attachments.is_empty() {
        content = MultiPart::mixed().multipart(content);
        for (name, data) in &out.attachments {
            content = content.singlepart(Part::new(name.clone()).body(data.clone(), octet.clone()));
        }
    }
    builder.multipart(content).map_err(err)
}

/// Saca del HTML las imágenes que van como datos (`src="data:image/…;base64,…"`) y las deja como
/// partes incrustadas, referidas por `cid:`: muchos programas de correo no muestran las primeras.
pub fn extract_inline(html: &str) -> (String, Vec<Inline>) {
    const MARK: &str = "src=\"data:image/";
    let mut result = String::with_capacity(html.len().min(1 << 20));
    let mut images = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(MARK) {
        let value = &rest[at + 5..];
        let Some(end) = value.find('"') else { break };
        let uri = &value[..end];
        let parsed = uri.strip_prefix("data:").and_then(|u| u.split_once(";base64,")).and_then(|(mime, data)| {
            let known = matches!(mime, "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/bmp");
            let bytes = base64::engine::general_purpose::STANDARD.decode(data.trim()).ok()?;
            known.then(|| (mime.to_string(), bytes))
        });
        result.push_str(&rest[..at]);
        match parsed {
            Some((mime, data)) => {
                let n = images.len() + 1;
                let cid = format!("imagen{n}@cofi-correo");
                let name = format!("imagen{n}.{}", mime.trim_start_matches("image/").replace("jpeg", "jpg"));
                result.push_str(&format!("src=\"cid:{cid}\""));
                images.push(Inline { cid, name, mime, data });
            }
            // Lo que no se entiende se deja como estaba.
            None => result.push_str(&rest[at..at + 5 + end + 1]),
        }
        rest = &value[end + 1..];
    }
    result.push_str(rest);
    (result, images)
}

/// Las palabras de una búsqueda. Cada una se busca por separado y el mensaje ha de tenerlas todas,
/// estén donde estén (una en el remitente y otra en el asunto, por ejemplo). Lo que va entre comillas
/// se busca junto, como una frase.
pub fn search_terms(query: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in query.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                if !quoted && !current.trim().is_empty() {
                    terms.push(current.trim().to_string());
                    current.clear();
                }
            }
            c if c.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    terms.push(std::mem::take(&mut current));
                }
            }
            c if c.is_control() => {}
            c => current.push(c),
        }
    }
    if !current.trim().is_empty() {
        terms.push(current.trim().to_string());
    }
    terms.truncate(8);
    terms
}

/// Lo que se le pide al servidor: todas las palabras (IMAP une los criterios con «y»). `TEXT` mira
/// cabeceras y cuerpo; `headers_only` se queda en asunto, remitente y destinatario, para servidores
/// que rechazan `TEXT`.
pub fn search_criteria(terms: &[String], headers_only: bool) -> String {
    let parts: Vec<String> = terms
        .iter()
        .map(|term| {
            let q = term.replace('\\', "\\\\").replace('"', "\\\"");
            if headers_only {
                format!("OR OR SUBJECT \"{q}\" FROM \"{q}\" TO \"{q}\"")
            } else {
                format!("TEXT \"{q}\"")
            }
        })
        .collect();
    parts.join(" ")
}

/// En minúsculas y sin tildes, para comparar «Rubén» con «ruben».
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            other => other,
        })
        .collect()
}

/// Si lo que se ve de un mensaje en la lista (asunto, remitente, destinatario) tiene todas las palabras.
pub fn header_matches(header: &Header, query: &str) -> bool {
    let seen = fold(&format!("{} {} {} {}", header.subject, header.from_name, header.from_addr, header.to));
    search_terms(query).iter().all(|term| seen.contains(&fold(term)))
}

/// Lo escrito en el editor, en texto sin formato.
pub fn html_to_plain(html: &str) -> String {
    let (html, _) = extract_inline(html);
    clean_text(&html2text::from_read(html.as_bytes(), 100))
}

/// Un texto sin formato como HTML, para empezar a editarlo.
pub fn plain_to_html(text: &str) -> String {
    text.trim_end().lines().map(|line| format!("<div>{}</div>", if line.trim().is_empty() { "<br>".to_string() } else { crate::signature::escape(line) })).collect()
}

pub fn base64_text(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

/// El mensaje en texto: lo escrito, la firma y, al final, lo citado.
pub fn plain_text(out: &Outgoing) -> String {
    let mut text = out.body.trim_end().to_string();
    if let Some(signature) = out.signature.as_ref().filter(|s| !s.plain.trim().is_empty()) {
        text.push_str("\n\n");
        text.push_str(signature.plain.trim());
    }
    if !out.quote.trim().is_empty() {
        text.push_str("\n\n");
        text.push_str(out.quote.trim());
    }
    text.push('\n');
    text
}

/// El mensaje en HTML: lo escrito, la firma y lo citado como cita.
pub fn html_text(out: &Outgoing, signature: &Signature) -> String {
    let lines = |text: &str| text.trim_end().lines().map(crate::signature::escape).collect::<Vec<_>>().join("<br>");
    let written = out.body_html.clone().unwrap_or_else(|| lines(&out.body));
    let mut html = format!("<div style=\"font-family:'Segoe UI',Arial,sans-serif;font-size:14px;color:#1e262c\">{written}</div>{}", signature.html);
    if let Some(original) = &out.quote_html {
        // El mensaje original, tal como llegó, debajo de lo escrito y de la firma.
        html.push_str(&format!("<div style=\"border-top:1px solid #c5ced3;margin-top:16px;padding-top:10px\">{original}</div>"));
    } else if !out.quote.trim().is_empty() {
        let quoted: String = out.quote.trim().lines().map(|l| l.strip_prefix("> ").or_else(|| l.strip_prefix('>')).unwrap_or(l)).collect::<Vec<_>>().join("\n");
        html.push_str(&format!("<blockquote style=\"margin:14px 0 0;padding-left:10px;border-left:2px solid #c5ced3;color:#555;font-family:'Segoe UI',Arial,sans-serif;font-size:13px\">{}</blockquote>", lines(&quoted)));
    }
    html
}

pub fn send_mail(account: &Account, password: &str, out: &Outgoing) -> Result<Vec<u8>, String> {
    use lettre::transport::smtp::authentication::Credentials;
    use lettre::{SmtpTransport, Transport as _};
    let message = build_message(account, out)?;
    let host = account.smtp_host.trim();
    let credentials = Credentials::new(account.user.trim().to_string(), password.to_string());
    let mailer = match account.smtp_security {
        Security::Tls => SmtpTransport::relay(host).map_err(err)?.port(account.smtp_port).credentials(credentials).build(),
        Security::StartTls => SmtpTransport::starttls_relay(host).map_err(err)?.port(account.smtp_port).credentials(credentials).build(),
        Security::None => SmtpTransport::builder_dangerous(host).port(account.smtp_port).build(),
    };
    mailer.send(&message).map_err(|e| format!("No se pudo enviar: {e}"))?;
    Ok(message.formatted())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_encode_to_modified_utf7_and_back() {
        for name in ["Clientes", "Facturación", "Compras & Ventas", "Año 2026/Señales", "日本語"] {
            let encoded = encode_mutf7(name);
            assert!(encoded.is_ascii(), "{encoded}");
            assert_eq!(decode_mutf7(&encoded), name);
        }
        assert_eq!(encode_mutf7("Facturación"), "Facturaci&APM-n");
    }

    #[test]
    fn a_draft_reads_back_with_its_recipients_subject_and_text() {
        let account = Account { email: "oficina@example.com".into(), ..Account::default() };
        let out = Outgoing { to: "cliente@example.com".into(), subject: "Presupuesto de fibra óptica".into(), body: "Hola,\nseguimos mañana.".into(), ..Outgoing::default() };
        let raw = draft_text(&account, &out);
        let header = parse_header(&raw);
        assert_eq!(header.subject, "Presupuesto de fibra óptica");
        assert_eq!(header.to, "cliente@example.com");
        assert!(parse_body(&raw).expect("parses").text.contains("seguimos mañana"));
        // Un borrador sin destinatario también se puede guardar.
        assert!(!draft_text(&account, &Outgoing::default()).is_empty());
    }

    #[test]
    fn a_signed_message_goes_out_as_text_and_html_with_the_signature_images_inside() {
        let account = Account { name: "Carmen Ramos".into(), role: "Administrativa".into(), email: "carmen@example.com".into(), ..Account::default() };
        let signature = crate::signature::cofi(&account);
        let out = Outgoing { to: "a@example.com".into(), subject: "Hola".into(), body: "Buenos días,\nle escribo por <la factura>.".into(), quote: "El lunes, X escribió:\n> texto anterior".into(), signature: Some(signature), attachments: vec![("nota.txt".into(), b"n".to_vec())], ..Outgoing::default() };
        let bytes = build_message(&account, &out).expect("builds").formatted();
        let body = parse_body(&bytes).expect("parses");
        // La parte de texto: lo escrito, luego la firma y al final lo citado.
        let (wrote, signed, quoted) = (body.text.find("le escribo").expect("body"), body.text.find("Carmen Ramos").expect("signature"), body.text.find("texto anterior").expect("quote"));
        assert!(wrote < signed && signed < quoted);
        let html = body.html.expect("has an html part");
        assert!(html.contains("&lt;la factura&gt;"), "what the user typed is escaped");
        assert!(html.contains("cid:cofi-logo") && html.contains("<blockquote"));
        let cids: Vec<&str> = body.attachments.iter().filter_map(|a| a.cid.as_deref()).collect();
        assert!(cids.contains(&"cofi-logo") && cids.contains(&"cofi-qr"), "{cids:?}");
        assert!(body.attachments.iter().any(|a| a.name == "nota.txt" && a.cid.is_none()));
    }

    #[test]
    fn a_formatted_message_keeps_its_formatting_and_sends_its_pictures_as_inline_parts() {
        let account = Account { email: "oficina@example.com".into(), ..Account::default() };
        let picture = base64_text(b"\x89PNG-datos");
        let written = format!("<div>Hola <b style=\"color:#c00\">Ana</b></div><img src=\"data:image/png;base64,{picture}\" width=\"200\"><img src=\"data:text/html;base64,AAAA\">");
        let out = Outgoing { to: "a@example.com".into(), body: html_to_plain(&written), body_html: Some(written), ..Outgoing::default() };
        let body = parse_body(&build_message(&account, &out).expect("builds").formatted()).expect("parses");
        assert!(body.text.contains("Hola") && body.text.contains("Ana"));
        let html = body.html.expect("has an html part");
        assert!(html.contains("<b style=\"color:#c00\">Ana</b>"), "{html}");
        assert!(html.contains("src=\"cid:imagen1@cofi-correo\"") && !html.contains("data:image/png"), "{html}");
        assert!(html.contains("data:text/html"), "what is not a picture stays as written");
        let inline: Vec<&Attachment> = body.attachments.iter().filter(|a| a.cid.is_some()).collect();
        assert_eq!(inline.len(), 1);
        assert_eq!(inline[0].data, b"\x89PNG-datos");
        // El borrador conserva el formato.
        let draft = parse_body(&draft_text(&account, &out)).expect("draft parses");
        assert!(draft.html.is_some_and(|h| h.contains("<b style=\"color:#c00\">Ana</b>")));
    }

    #[test]
    fn a_search_asks_for_every_word_wherever_it_is_and_keeps_quoted_phrases_together() {
        assert_eq!(search_terms("  marley   factura "), ["marley", "factura"]);
        assert_eq!(search_terms("\"factura agosto\" marley"), ["factura agosto", "marley"]);
        assert!(search_terms("   ").is_empty());
        assert_eq!(search_criteria(&search_terms("marley factura"), false), "TEXT \"marley\" TEXT \"factura\"");
        assert_eq!(search_criteria(&search_terms("a\\b"), true), "OR OR SUBJECT \"a\\\\b\" FROM \"a\\\\b\" TO \"a\\\\b\"");
        // Una palabra en el remitente y otra en el asunto: el mensaje casa; sin tildes también.
        let header = Header { from_name: "Rubén Marley Legal.".into(), from_addr: "ruben@example.com".into(), subject: "Factura agosto.".into(), ..Header::default() };
        assert!(header_matches(&header, "marley factura"));
        assert!(header_matches(&header, "ruben FACTURA"));
        assert!(!header_matches(&header, "marley presupuesto"));
        assert!(header_matches(&header, ""));
    }

    #[test]
    fn a_reply_carries_the_original_message_as_it_arrived_with_its_images() {
        let account = Account { email: "oficina@example.com".into(), ..Account::default() };
        let original = "<p>Hola <b>Robert</b> <img src=\"cid:foto@x\"></p>";
        let out = Outgoing { to: "a@example.com".into(), body: "Gracias.".into(), quote: "> Hola Robert".into(), quote_html: Some(original.into()), quote_inline: vec![Inline { cid: "foto@x".into(), name: "foto.png".into(), mime: "image/png".into(), data: b"\x89PNG".to_vec() }], ..Outgoing::default() };
        let body = parse_body(&build_message(&account, &out).expect("builds").formatted()).expect("parses");
        let html = body.html.expect("has html even without a signature");
        assert!(html.find("Gracias.").expect("reply") < html.find("<b>Robert</b>").expect("original"), "the reply goes above the original");
        assert!(body.attachments.iter().any(|a| a.cid.as_deref() == Some("foto@x")));
        assert!(body.text.contains("Gracias.") && body.text.contains("> Hola Robert"));
    }

    #[test]
    fn a_read_receipt_is_requested_only_when_asked() {
        let account = Account { email: "oficina@example.com".into(), ..Account::default() };
        let plain = Outgoing { to: "a@example.com".into(), body: "hola".into(), ..Outgoing::default() };
        let asked = Outgoing { receipt: true, ..plain.clone() };
        let header = "Disposition-Notification-To: <oficina@example.com>";
        assert!(String::from_utf8_lossy(&build_message(&account, &asked).expect("builds").formatted()).contains(header));
        assert!(!String::from_utf8_lossy(&build_message(&account, &plain).expect("builds").formatted()).contains("Disposition-Notification-To"));
    }

    #[test]
    fn folder_names_decode_from_modified_utf7() {
        assert_eq!(decode_mutf7("INBOX"), "INBOX");
        assert_eq!(decode_mutf7("Facturaci&APM-n"), "Facturación");
        assert_eq!(decode_mutf7("Compras &- Ventas"), "Compras & Ventas");
    }

    #[test]
    fn special_folders_are_recognised_by_attribute_or_name() {
        assert_eq!(folder_kind("INBOX", "INBOX", &[]), FolderKind::Inbox);
        assert_eq!(folder_kind("X", "X", &["custom(\"\\\\sent\")".into()]), FolderKind::Sent);
        assert_eq!(folder_kind("INBOX.Papelera", "INBOX.Papelera", &[]), FolderKind::Trash);
        assert_eq!(folder_kind("Clientes", "Clientes", &[]), FolderKind::Other);
    }

    #[test]
    fn headers_decode_encoded_words_and_addresses() {
        let raw = b"From: =?UTF-8?Q?Luc=C3=ADa_Gallego?= <lucia@example.com>\r\nTo: a@example.com, B <b@example.com>\r\nSubject: =?UTF-8?B?UHJvcHVlc3RhIGRlIGZpYnJhIMOzcHRpY2E=?=\r\nDate: Mon, 23 Nov 2026 10:42:00 +0100\r\n\r\n";
        let h = parse_header(raw);
        assert_eq!(h.from_name, "Lucía Gallego");
        assert_eq!(h.from_addr, "lucia@example.com");
        assert_eq!(h.to, "a@example.com, b@example.com");
        assert_eq!(h.subject, "Propuesta de fibra óptica");
        assert!(h.timestamp > 0);
    }

    #[test]
    fn a_sent_message_reads_back_with_its_text_and_attachment() {
        let account = Account { name: "Oficina".into(), email: "oficina@example.com".into(), ..Account::default() };
        let out = Outgoing { to: "cliente@example.com; otro@example.com".into(), subject: "Presupuesto".into(), body: "Hola,\nadjunto el presupuesto.".into(), attachments: vec![("presupuesto.txt".into(), b"123 EUR".to_vec())], ..Outgoing::default() };
        let bytes = build_message(&account, &out).expect("message builds").formatted();
        let body = parse_body(&bytes).expect("message parses");
        assert!(body.text.contains("adjunto el presupuesto"));
        assert_eq!(body.to, "cliente@example.com, otro@example.com");
        assert_eq!(body.attachments.len(), 1);
        assert_eq!(body.attachments[0].name, "presupuesto.txt");
        assert_eq!(body.attachments[0].data, b"123 EUR");
    }

    #[test]
    fn a_message_without_recipient_or_with_a_bad_address_is_refused() {
        let account = Account { email: "oficina@example.com".into(), ..Account::default() };
        assert!(build_message(&account, &Outgoing::default()).is_err());
        assert!(build_message(&account, &Outgoing { to: "no-es-correo".into(), ..Outgoing::default() }).is_err());
    }

    #[test]
    fn invisible_filler_and_runs_of_blank_lines_are_removed_from_the_text() {
        let cleaned = clean_text("Hola\u{034F}\u{200C}\u{00AD} mundo\r\n\u{200B}\u{200B}\r\n\r\n\r\nPrecios\u{00A0}bajos  \r\n");
        assert_eq!(cleaned, "Hola mundo\n\nPrecios bajos");
    }

    #[test]
    fn a_blind_copy_goes_in_the_envelope_but_not_in_the_headers() {
        let account = Account { email: "oficina@example.com".into(), ..Account::default() };
        let out = Outgoing { to: "a@example.com".into(), bcc: "oculto@example.com".into(), body: "hola".into(), ..Outgoing::default() };
        let message = build_message(&account, &out).expect("builds");
        assert!(message.envelope().to().iter().any(|a| a.to_string() == "oculto@example.com"));
        assert!(!String::from_utf8_lossy(&message.formatted()).contains("oculto@example.com"));
    }

    #[test]
    fn the_html_view_embeds_inline_images_and_blocks_remote_content_until_asked() {
        let raw = b"From: a@example.com\r\nContent-Type: multipart/related; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>Hola <img src=\"cid:logo@x\"> <img src=\"https://example.com/p.gif\"></p>\r\n--b\r\nContent-Type: image/png\r\nContent-ID: <logo@x>\r\nContent-Transfer-Encoding: base64\r\n\r\niVBORw0KGgo=\r\n--b--\r\n";
        let body = parse_body(raw).expect("parses");
        assert_eq!(body.attachments.len(), 1, "the inline image without a file name is kept");
        let page = html_view(&body, false).expect("has html");
        assert!(page.contains("data:image/png;base64,iVBORw0KGgo="));
        assert!(!page.contains("cid:logo@x"));
        assert!(page.contains("img-src data:\""), "remote images are blocked by default");
        assert!(page.contains("default-src 'none'"));
        assert!(html_view(&body, true).expect("has html").contains("img-src data: https: http:"));
        assert!(html_view(&Body::default(), false).is_none(), "a text-only message has no page");
    }

    #[test]
    fn markup_sent_in_the_text_part_is_read_as_text_not_shown_raw() {
        let raw = b"From: a@example.com\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n<meta http-equiv=\"Content-Type\" content=\"text/html;charset=utf-8\"><p>Buenas tardes,</p><p>Indicamos acceso a la API</p><img src=\"data:image/png;base64,iVBORw0KGgo=\">\r\n";
        let body = parse_body(raw).expect("parses");
        assert!(body.text.contains("Buenas tardes,") && body.text.contains("Indicamos acceso a la API"));
        assert!(!body.text.contains("<p>") && !body.text.contains("iVBORw0KGgo"), "{}", body.text);
        // Un texto normal con un signo menor que no se toca.
        let plain = parse_body(b"From: a@example.com\r\n\r\nprecio < 5 y a > b\r\n").expect("parses");
        assert_eq!(plain.text, "precio < 5 y a > b");
    }

    #[test]
    fn an_html_only_message_is_shown_as_text() {
        let raw = b"From: a@example.com\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<html><body><p>Hola <b>mundo</b></p></body></html>\r\n";
        let body = parse_body(raw).expect("parses");
        assert!(body.text.contains("Hola"));
        assert!(!body.text.contains("<p>"));
    }
}
