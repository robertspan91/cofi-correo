//! COFI Correo: cliente de correo IMAP/SMTP con cinta de pestañas, de la suite ofimática de COFI.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod mail;
mod model;
mod signature;
mod update;
#[cfg(windows)]
mod webpane;

use egui::{vec2, Align, Align2, Color32, FontId, Layout, RichText, Sense};
use model::*;
use std::sync::mpsc::{channel, Receiver, Sender};

const NAVY: Color32 = Color32::from_rgb(0x18, 0x40, 0x50);
const ACCENT: Color32 = Color32::from_rgb(0x14, 0x70, 0x9A);
const ACCENT_SOFT: Color32 = Color32::from_rgb(0xDD, 0xEE, 0xF6);
const MUTED: Color32 = Color32::from_rgb(0x66, 0x6E, 0x74);
const INK: Color32 = Color32::from_rgb(0x1E, 0x26, 0x2C);
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Las cinco etiquetas: nombre y color. En el servidor son `$label1`…`$label5`, como en otros programas de correo.
const LABELS: [(&str, Color32); 5] = [
    ("Importante", Color32::from_rgb(0xD6, 0x3B, 0x2F)),
    ("Trabajo", Color32::from_rgb(0xE0, 0x8A, 0x00)),
    ("Personal", Color32::from_rgb(0x2E, 0x9E, 0x5B)),
    ("Pendiente", Color32::from_rgb(0x2B, 0x6C, 0xD4)),
    ("Más tarde", Color32::from_rgb(0x8E, 0x4E, 0xC6)),
];
const PANEL: Color32 = Color32::from_rgb(0xF6, 0xF6, 0xF6);

/// Textos de la interfaz: el español es la clave; aquí va su versión en inglés.
fn english(es: &'static str) -> &'static str {
    match es {
        "Correo" => "Mail",
        "Archivo" => "File",
        "Inicio" => "Home",
        "Vista" => "View",
        "Añadir cuenta…" => "Add account…",
        "Quitar cuenta" => "Remove account",
        "Desde" => "From",
        "Mover a" => "Move to",
        "Abrir en otra ventana" => "Open in a new window",
        "Buscar actualizaciones" => "Check for updates",
        "Actualización disponible" => "Update available",
        "Hay una versión nueva de COFI Correo:" => "A new version of COFI Correo is available:",
        "Actualizar ahora" => "Update now",
        "Más tarde" => "Later",
        "Descargando la actualización…" => "Downloading the update…",
        "Ya tienes la última versión." => "You already have the latest version.",
        "El programa se cerrará para instalarla; después ábrelo de nuevo." => "The program will close to install it; open it again afterwards.",
        "Firma que se añadirá:" => "Signature that will be added:",
        "Debajo irá el mensaje original, tal como llegó." => "The original message will go below, as it arrived.",
        "Enviado" => "Sent",
        "Borrar la búsqueda" => "Clear the search",
        "Cargo" => "Job title",
        "Firma de COFI" => "COFI signature",
        "Texto" => "Text",
        "Sin firma" => "No signature",
        "Incluir la firma" => "Include the signature",
        "Texto citado" => "Quoted text",
        "Imágenes" => "Images",
        "Cargar las imágenes remotas" => "Load remote images",
        "Avisos" => "Alerts",
        "Sonido al llegar correo" => "Sound when mail arrives",
        "La firma lleva el nombre, el cargo y el correo de esta cuenta." => "The signature carries this account's name, job title and address.",
        "Ver con formato" => "Show formatted",
        "Ver como texto" => "Show as text",
        "Mostrar imágenes remotas" => "Show remote images",
        "Etiqueta" => "Label",
        "Importante" => "Important",
        "Trabajo" => "Work",
        "Pendiente" => "To do",
        "Más tarde" => "Later",
        "Nueva carpeta…" => "New folder…",
        "Nueva carpeta" => "New folder",
        "Crear" => "Create",
        "Guardar borrador" => "Save draft",
        "Editar borrador" => "Edit draft",
        "Pedir confirmación de lectura" => "Request a read receipt",
        "Solo no leídos" => "Unread only",
        "seleccionados" => "selected",
        "Marcar\nleído" => "Mark\nread",
        "Cancelar búsqueda" => "Cancel search",
        "Correo nuevo" => "New mail",
        "Grupo" => "Group",
        "Firma" => "Signature",
        "Buscar en el servidor" => "Search on the server",
        "Buscando en el servidor…" => "Searching the server…",
        "Resultados del servidor" => "Server results",
        "Cerrar" => "Close",
        "Abrir" => "Open",
        "Marcar como leído" => "Mark as read",
        "Marcar como no leído" => "Mark as unread",
        "Ver en el navegador" => "Open in browser",
        "Imprimir" => "Print",
        "Sincronizando…" => "Syncing…",
        "Puedes arrastrar archivos a esta ventana para adjuntarlos." => "You can drag files onto this window to attach them.",
        "Se abre en el navegador; imprime desde allí con Ctrl+P." => "Opens in the browser; print from there with Ctrl+P.",
        "Salir" => "Exit",
        "Nuevo\ncorreo" => "New\nemail",
        "Responder" => "Reply",
        "Responder\na todos" => "Reply\nall",
        "Reenviar" => "Forward",
        "Demasiado grande para adjuntarlo" => "Too large to attach",
        "Responder a todos" => "Reply all",
        "Eliminar" => "Delete",
        "Marcar\nno leído" => "Mark\nunread",
        "Enviar y\nrecibir" => "Send and\nreceive",
        "Nuevo" => "New",
        "Organizar" => "Organise",
        "Sincronizar" => "Sync",
        "Idioma" => "Language",
        "Buscar en esta carpeta" => "Search this folder",
        "Carpetas" => "Folders",
        "Bandeja de entrada" => "Inbox",
        "Enviados" => "Sent",
        "Borradores" => "Drafts",
        "Papelera" => "Trash",
        "Correo no deseado" => "Junk",
        "Archivo de correo" => "Archive",
        "Selecciona un mensaje para leerlo." => "Select a message to read it.",
        "No hay mensajes." => "No messages.",
        "Para" => "To",
        "CC" => "Cc",
        "Asunto" => "Subject",
        "Enviar" => "Send",
        "Adjuntar…" => "Attach…",
        "Mensaje nuevo" => "New message",
        "Enviando…" => "Sending…",
        "Enviado." => "Sent.",
        "Conectando…" => "Connecting…",
        "Conectado" => "Connected",
        "Sin conexión" => "Offline",
        "Cuenta de correo" => "Mail account",
        "Nombre" => "Name",
        "Dirección de correo" => "Email address",
        "Usuario" => "User name",
        "Contraseña" => "Password",
        "Servidor IMAP" => "IMAP server",
        "Servidor SMTP" => "SMTP server",
        "Puerto" => "Port",
        "Seguridad" => "Security",
        "Guardar y conectar" => "Save and connect",
        "Cancelar" => "Cancel",
        "Sin cifrar" => "Unencrypted",
        "Guardar adjunto" => "Save attachment",
        "Adjuntos" => "Attachments",
        "Cargando…" => "Loading…",
        "(sin asunto)" => "(no subject)",
        "escribió" => "wrote",
        "Mensaje reenviado" => "Forwarded message",
        "De" => "From",
        "mensajes" => "messages",
        "no leídos" => "unread",
        "Modo de demostración: datos ficticios, sin conexión" => "Demo mode: sample data, offline",
        other => other,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Home,
    View,
}

#[derive(Default)]
struct Compose {
    /// Índice de la cuenta desde la que se envía.
    from: usize,
    out: Outgoing,
    sending: bool,
    /// El último campo de direcciones con el cursor: 0 Para, 1 CC, 2 CCO.
    field: u8,
    /// El borrador del servidor del que sale este mensaje; se borra al enviarlo.
    draft: Option<(String, u32)>,
    /// El usuario quitó la firma de este mensaje.
    no_signature: bool,
    /// La cuenta para la que se preparó la firma puesta; al cambiar de cuenta se rehace.
    signed_for: Option<usize>,
    /// Las imágenes de la firma, para enseñarla en la ventana.
    signature_images: Vec<egui::TextureHandle>,
    /// El editor con formato.
    #[cfg(windows)]
    editor: Option<webpane::Editor>,
    /// El editor no pudo crearse: se escribe en texto sin formato.
    editor_failed: bool,
    /// Enviar (o guardar el borrador, si `true`) en ese instante: deja al editor entregar lo último escrito.
    due: Option<(std::time::Instant, bool)>,
}

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const u16, module: isize, flags: u32) -> i32;
}

/// Toca el sonido que Windows tiene puesto para el correo nuevo, sin esperar a que acabe.
fn new_mail_sound() {
    #[cfg(windows)]
    {
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_ALIAS: u32 = 0x0001_0000;
        let play = |alias: &str| {
            let wide: Vec<u16> = alias.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `wide` es una cadena UTF-16 terminada en cero que vive durante la llamada; con SND_ALIAS
            // Windows la copia antes de volver, y el módulo nulo es lo que pide un alias del sistema.
            unsafe { PlaySoundW(wide.as_ptr(), 0, SND_ALIAS | SND_ASYNC | SND_NODEFAULT) != 0 }
        };
        // Si el esquema de sonidos no tiene el de correo, vale el de las notificaciones.
        if !play("MailBeep") {
            play("SystemNotification");
        }
    }
}

/// Parte una línea en trozos de texto y direcciones web (`true`): lo que empieza por `http://`,
/// `https://` o `www.` hasta el primer espacio, sin la puntuación con la que acaba la frase.
fn split_links(line: &str) -> Vec<(&str, bool)> {
    let mut parts: Vec<(&str, bool)> = Vec::new();
    let mut from = 0;
    let mut search = 0;
    while let Some(found) = ["https://", "http://", "www."].iter().filter_map(|mark| line[search..].find(mark)).min() {
        let start = search + found;
        let tail = &line[start..];
        let end = tail.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '«' | '»')).unwrap_or(tail.len());
        let url = tail[..end].trim_end_matches(['.', ',', ';', ':', ')', ']', '!', '?', '\'']);
        // Un «www.» pegado a otra palabra, o el prefijo a secas, no es una dirección.
        let glued = line[..start].chars().next_back().is_some_and(char::is_alphanumeric);
        let bare = url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").is_empty();
        if glued || bare {
            search = start + end.max(1);
            continue;
        }
        if start > from {
            parts.push((&line[from..start], false));
        }
        parts.push((url, true));
        from = start + url.len();
        search = from;
    }
    if from < line.len() {
        parts.push((&line[from..], false));
    }
    parts
}

/// El texto de un mensaje, con sus direcciones web como enlaces que abren el navegador.
fn linked_text(ui: &mut egui::Ui, text: &str) {
    let label = |ui: &mut egui::Ui, text: &str| {
        ui.add(egui::Label::new(RichText::new(text).size(14.0)).wrap().selectable(true));
    };
    // Las líneas sin enlaces van juntas, para poder seleccionarlas de una vez.
    let mut plain = String::new();
    for line in text.lines() {
        let parts = split_links(line);
        if !parts.iter().any(|(_, link)| *link) {
            plain.push_str(line);
            plain.push('\n');
            continue;
        }
        if !plain.is_empty() {
            label(ui, plain.trim_end_matches('\n'));
            plain.clear();
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (part, link) in parts {
                if link {
                    let url = if part.starts_with("www.") { format!("https://{part}") } else { part.to_string() };
                    ui.add(egui::Hyperlink::from_label_and_url(RichText::new(part).size(14.0), url).open_in_new_tab(true));
                } else {
                    label(ui, part);
                }
            }
        });
    }
    if !plain.is_empty() {
        label(ui, plain.trim_end_matches('\n'));
    }
}

/// La página del editor con formato, con su contenido de partida.
#[cfg_attr(not(windows), allow(dead_code))]
fn editor_page(english: bool, initial: &str) -> String {
    let nonce = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) ^ (std::process::id() as u128) << 64);
    include_str!("../assets/editor.html").replace("{{LANG}}", if english { "en" } else { "es" }).replace("{{NONCE}}", &nonce).replace("{{BODY}}", &mail::base64_text(initial.as_bytes()))
}

impl Compose {
    /// Coloca el editor con formato en `rect` (o lo esconde) y recoge lo escrito. Devuelve un aviso, si lo hay.
    #[cfg(windows)]
    fn edit(&mut self, ctx: &egui::Context, rect: Option<egui::Rect>, title: &str, english: bool) -> Option<String> {
        if self.editor_failed {
            return None;
        }
        if self.editor.is_none() {
            let initial = self.out.body_html.clone().unwrap_or_else(|| mail::plain_to_html(&self.out.body));
            match webpane::Editor::for_window_titled(title, &editor_page(english, &initial)) {
                // La ventana se crea al terminar el primer fotograma; se vuelve a intentar en el siguiente.
                None => {
                    ctx.request_repaint();
                    return None;
                }
                Some(Ok(editor)) => self.editor = Some(editor),
                Some(Err(_)) => {
                    self.editor_failed = true;
                    return None;
                }
            }
        }
        // Un menú desplegable de la ventana quedaría tapado por el editor.
        let covered = ctx.memory(|m| m.any_popup_open());
        let scale = ctx.pixels_per_point();
        let placed = {
            let editor = self.editor.as_mut()?;
            match rect.filter(|_| !covered) {
                Some(rect) => editor.place([rect.min.x * scale, rect.min.y * scale, rect.width() * scale, rect.height() * scale]).is_ok(),
                None => {
                    editor.hide();
                    true
                }
            }
        };
        if !placed {
            self.editor = None;
            self.editor_failed = true;
            return None;
        }
        let editor = self.editor.as_ref()?;
        // Un clic en el resto de la ventana le quita el teclado al editor.
        if ctx.input(|i| i.pointer.any_pressed()) {
            editor.release_focus();
        }
        let edited = editor.take();
        if let Some(html) = edited.html {
            self.out.body = mail::html_to_plain(&html);
            self.out.body_html = Some(html);
        }
        self.out.attachments.extend(edited.files);
        edited.too_big.first().cloned()
    }

    #[cfg(not(windows))]
    fn edit(&mut self, _ctx: &egui::Context, _rect: Option<egui::Rect>, _title: &str, _english: bool) -> Option<String> {
        self.editor_failed = true;
        None
    }

    /// Hay editor con formato (o lo habrá en cuanto exista la ventana).
    fn rich(&self) -> bool {
        cfg!(windows) && !self.editor_failed
    }
}

/// Una cuenta abierta: su configuración, su hilo de correo y sus carpetas.
struct Mailbox {
    account: Account,
    password: String,
    tx: Sender<Cmd>,
    rx: Receiver<Event>,
    folders: Vec<Folder>,
    connected: bool,
    connecting: bool,
    /// Órdenes enviadas al servidor que aún no han contestado.
    pending: u32,
    /// Sin leer en la bandeja de entrada, según el servidor; `None` hasta la primera respuesta.
    unseen: Option<u32>,
}

impl Mailbox {
    fn open(ctx: &egui::Context, account: Account, password: String) -> Self {
        let (tx, worker_rx) = channel();
        let (worker_tx, rx) = channel();
        let wake = ctx.clone();
        mail::spawn(worker_rx, worker_tx, move || wake.request_repaint());
        Self { account, password, tx, rx, folders: Vec::new(), connected: false, connecting: false, pending: 0, unseen: None }
    }

    fn connect(&mut self) {
        self.connecting = true;
        let _ = self.tx.send(Cmd::Connect(self.account.clone(), self.password.clone()));
    }
}

/// Un mensaje abierto en su propia ventana.
struct OpenMail {
    id: u64,
    header: Header,
    body: Option<Body>,
    /// El título de su ventana: el asunto más una marca invisible que lo hace único, para dar con ella.
    title: String,
    /// La cuenta a la que pertenece.
    account: usize,
    /// Su visor de HTML.
    #[cfg(windows)]
    web: Option<webpane::WebPane>,
    web_failed: bool,
}

impl OpenMail {
    /// Coloca el visor de HTML de esta ventana en `rect`, creándolo cuando la ventana ya existe.
    #[cfg(windows)]
    fn show_html(&mut self, ctx: &egui::Context, rect: egui::Rect, remote: bool) {
        let Some(body) = &self.body else { return };
        if self.web.is_none() {
            match webpane::WebPane::for_window_titled(&self.title) {
                // La ventana se crea al terminar el primer fotograma; se vuelve a intentar en el siguiente.
                None => {
                    ctx.request_repaint();
                    return;
                }
                Some(Ok(web)) => self.web = Some(web),
                Some(Err(_)) => {
                    self.web_failed = true;
                    return;
                }
            }
        }
        let scale = ctx.pixels_per_point();
        let key = (self.header.folder.clone(), self.header.uid, remote);
        let px = [rect.min.x * scale, rect.min.y * scale, rect.width() * scale, rect.height() * scale];
        if let Some(web) = &mut self.web {
            if web.show(px, &key, || mail::html_view(body, remote).unwrap_or_default()).is_err() {
                self.web_failed = true;
                web.hide();
            }
        }
    }

    #[cfg(not(windows))]
    fn show_html(&mut self, _ctx: &egui::Context, _rect: egui::Rect, _remote: bool) {
        let _ = &self.title;
    }
}

enum UpdateMsg {
    Checked(Result<Option<update::Update>, String>),
    Downloaded(Result<std::path::PathBuf, String>),
}

enum Action {
    Compose,
    Reply { all: bool },
    Forward,
    Delete,
    MarkUnread,
    DeleteMsg(String, u32),
    SetSeen(String, u32, bool),
    /// Marca como leídos o no leídos los mensajes seleccionados.
    BulkSeen(bool),
    Label(String, u32, u8, bool),
    EditDraft(String, u32),
    NewFolder,
    ToggleMarked(String, u32),
    SetMarked(Vec<(String, u32)>),
    Move(String, u32, String),
    Search,
    CancelSearch,
    CloseSearch,
    Print,
    Refresh,
    OpenFolder(usize, String),
    OpenMessage(String, u32),
    OpenWindow(String, u32),
    CheckUpdate,
    Account(Option<usize>),
    Quit,
}

struct App {
    cfg: Config,
    ctx: egui::Context,
    boxes: Vec<Mailbox>,
    /// La carpeta abierta: índice de la cuenta y nombre de la carpeta en el servidor.
    current: Option<(usize, String)>,
    messages: Vec<Header>,
    selected: Option<u32>,
    /// La carpeta del mensaje seleccionado: junto con `selected` lo identifica (los uid se repiten entre carpetas).
    selected_folder: String,
    body: Option<Body>,
    /// Direcciones vistas, para proponerlas al escribir destinatarios.
    contacts: Vec<String>,
    /// Búsqueda en el servidor en curso: carpetas hechas y total.
    search: Option<(usize, usize)>,
    /// Para anular la búsqueda en curso.
    search_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// La lista muestra resultados del servidor en vez de la carpeta.
    search_results: bool,
    /// Imágenes adjuntas del mensaje abierto, ya decodificadas.
    images: Vec<egui::TextureHandle>,
    images_ready: bool,
    /// Los mensajes seleccionados (carpeta y uid); con Ctrl o Mayús se seleccionan varios.
    marked: Vec<(String, u32)>,
    /// Desde dónde se extiende la selección con Mayús.
    anchor: Option<(String, u32)>,
    only_unread: bool,
    /// Se pulsó la × del buscador en este fotograma.
    clear_requested: bool,
    /// Los mensajes abiertos en ventanas propias.
    windows: Vec<OpenMail>,
    next_window: u64,
    update_tx: Sender<UpdateMsg>,
    update_rx: Receiver<UpdateMsg>,
    /// La versión nueva que se ofrece instalar.
    update_offer: Option<update::Update>,
    update_downloading: bool,
    /// La comprobación la pidió el usuario: se le dice también si no hay nada nuevo o si falló.
    update_manual: bool,
    /// El nombre que se está escribiendo para una carpeta nueva.
    new_folder: Option<String>,
    /// Al llegar el cuerpo del mensaje abierto, pasarlo a la ventana de redactar.
    draft_wanted: bool,
    /// El visor de HTML (WebView2), creado al abrir el primer mensaje con formato.
    #[cfg(windows)]
    web: Option<webpane::WebPane>,
    /// El visor no se pudo crear: los mensajes se muestran como texto.
    web_failed: bool,
    /// Dónde va el visor en este fotograma; `None` si no toca mostrarlo.
    web_rect: Option<egui::Rect>,
    /// Mostrar las imágenes remotas del mensaje abierto.
    show_remote: bool,
    /// Ver el mensaje como texto aunque traiga formato.
    text_mode: bool,
    /// Cuándo se preguntó por última vez al servidor si hay correo nuevo (segundos de la interfaz).
    last_check: f64,
    notice: Option<&'static str>,
    error: Option<String>,
    filter: String,
    compose: Option<Compose>,
    /// La cuenta que se edita (`None`: una nueva), sus datos y la contraseña escrita.
    account_dialog: Option<(Option<usize>, Account, String)>,
    tab: Tab,
    logo: Option<egui::TextureHandle>,
    demo: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, demo: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        ctx.set_theme(egui::Theme::Light);
        ctx.all_styles_mut(|style| {
            style.visuals.selection.bg_fill = ACCENT_SOFT;
            style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
            style.visuals.hyperlink_color = ACCENT;
            style.visuals.panel_fill = Color32::WHITE;
            style.visuals.override_text_color = Some(INK);
            style.spacing.item_spacing = vec2(8.0, 6.0);
            style.spacing.button_padding = vec2(10.0, 5.0);
        });
        // Símbolos que la fuente incluida no trae (relojes, flechas…): los de Windows, si están.
        if let Ok(symbols) = std::fs::read("C:\\Windows\\Fonts\\seguisym.ttf") {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("symbols".to_owned(), egui::FontData::from_owned(symbols).into());
            for family in fonts.families.values_mut() {
                family.push("symbols".to_owned());
            }
            ctx.set_fonts(fonts);
        }
        let logo = image::load_from_memory(include_bytes!("../assets/logo-blanco.png")).ok().map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), egui::TextureOptions::LINEAR)
        });
        let cfg = if demo { Config::default() } else { Config::load() };
        let (update_tx, update_rx) = channel();
        let mut app = Self {
            cfg,
            ctx: ctx.clone(),
            boxes: Vec::new(),
            current: None,
            messages: Vec::new(),
            selected: None,
            selected_folder: String::new(),
            body: None,
            contacts: if demo { Vec::new() } else { load_contacts() },
            search: None,
            search_cancel: Default::default(),
            search_results: false,
            images: Vec::new(),
            images_ready: false,
            marked: Vec::new(),
            anchor: None,
            only_unread: false,
            clear_requested: false,
            windows: Vec::new(),
            next_window: 0,
            update_tx,
            update_rx,
            update_offer: None,
            update_downloading: false,
            update_manual: false,
            new_folder: None,
            draft_wanted: false,
            #[cfg(windows)]
            web: None,
            web_failed: false,
            web_rect: None,
            show_remote: true,
            text_mode: false,
            last_check: 0.0,
            notice: None,
            error: None,
            filter: String::new(),
            compose: None,
            account_dialog: None,
            tab: Tab::Home,
            logo,
            demo,
        };
        if demo {
            app.load_demo();
        } else {
            app.check_update(false);
            for (i, account) in app.cfg.accounts.clone().into_iter().enumerate() {
                let password = load_password(&account.email).unwrap_or_default();
                let mut mailbox = Mailbox::open(&ctx, account.clone(), password);
                if !mailbox.password.is_empty() && account.is_complete() {
                    mailbox.connect();
                } else if app.account_dialog.is_none() {
                    // Falta la contraseña (o algún dato): se pide para la primera cuenta a la que le falte.
                    app.account_dialog = Some((Some(i), account, String::new()));
                }
                app.boxes.push(mailbox);
            }
            if app.boxes.is_empty() {
                app.account_dialog = Some((None, Account { name: worker_name().unwrap_or_default(), ..Account::default() }, String::new()));
            }
        }
        app
    }

    fn t(&self, es: &'static str) -> &'static str {
        if self.cfg.lang == Lang::Es {
            es
        } else {
            english(es)
        }
    }

    fn send(&mut self, account: usize, cmd: Cmd) {
        if let Some(mailbox) = self.boxes.get_mut(account) {
            // Marcar leído no contesta; el resto sí, y mientras tanto se muestra actividad.
            // Solo cuentan las órdenes cuya respuesta cierra la espera.
            if !matches!(cmd, Cmd::SetSeen(..) | Cmd::SeenMany(..) | Cmd::Unseen | Cmd::SetLabel(..) | Cmd::CreateFolder(_) | Cmd::SaveDraft(_)) {
                mailbox.pending += 1;
            }
            let _ = mailbox.tx.send(cmd);
        }
    }

    /// Pregunta en segundo plano si hay una versión nueva publicada.
    fn check_update(&mut self, manual: bool) {
        self.update_manual = manual;
        let (tx, ctx) = (self.update_tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(UpdateMsg::Checked(update::check(VERSION)));
            ctx.request_repaint();
        });
    }

    fn poll_update(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.update_rx.try_recv() {
            match message {
                UpdateMsg::Checked(Ok(Some(offer))) => self.update_offer = Some(offer),
                UpdateMsg::Checked(Ok(None)) => {
                    if self.update_manual {
                        self.notice = Some("Ya tienes la última versión.");
                    }
                }
                // Al arrancar, un fallo de la comprobación no molesta; pedida a mano, se dice.
                UpdateMsg::Checked(Err(e)) => {
                    if self.update_manual {
                        self.error = Some(e);
                    }
                }
                UpdateMsg::Downloaded(Ok(path)) => match update::install(&path) {
                    Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => {
                        self.update_downloading = false;
                        self.error = Some(e);
                    }
                },
                UpdateMsg::Downloaded(Err(e)) => {
                    self.update_downloading = false;
                    self.error = Some(e);
                }
            }
        }
    }

    fn update_window(&mut self, ctx: &egui::Context) {
        let Some(offer) = self.update_offer.clone() else { return };
        let mut later = false;
        let mut start = false;
        egui::Window::new(self.t("Actualización disponible")).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(format!("{} {} (instalada: {VERSION})", self.t("Hay una versión nueva de COFI Correo:"), offer.version));
            ui.label(RichText::new(self.t("El programa se cerrará para instalarla; después ábrelo de nuevo.")).size(12.0).color(MUTED));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if self.update_downloading {
                    ui.add(egui::Spinner::new());
                    ui.label(self.t("Descargando la actualización…"));
                } else {
                    let button = egui::Button::new(RichText::new(self.t("Actualizar ahora")).color(Color32::WHITE).strong()).fill(ACCENT);
                    if ui.add(button).clicked() {
                        start = true;
                    }
                    if ui.button(self.t("Más tarde")).clicked() {
                        later = true;
                    }
                }
            });
        });
        if start {
            self.update_downloading = true;
            let (tx, ctx) = (self.update_tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(UpdateMsg::Downloaded(update::download(&offer)));
                ctx.request_repaint();
            });
        } else if later {
            self.update_offer = None;
        }
    }

    /// Las ventanas de los mensajes abiertos aparte: cabecera y, debajo, el mensaje con su formato.
    fn mail_windows(&mut self, ctx: &egui::Context) {
        let mut windows = std::mem::take(&mut self.windows);
        let mut print: Option<usize> = None;
        // 0 responder, 1 responder a todos, 2 reenviar, 3 eliminar.
        let mut wanted: Option<(usize, u8)> = None;
        let mut keep = vec![true; windows.len()];
        let remote = !self.cfg.block_remote;
        for (index, mail) in windows.iter_mut().enumerate() {
            let subject = if mail.header.subject.is_empty() { self.t("(sin asunto)").to_string() } else { mail.header.subject.clone() };
            let viewport = egui::ViewportBuilder::default().with_title(mail.title.clone()).with_inner_size([860.0, 680.0]).with_min_inner_size([420.0, 300.0]);
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(("correo", mail.id)), viewport, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    keep[index] = false;
                }
                let mut html_rect = None;
                egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(22, 16))).show(ctx, |ui| {
                    ui.label(RichText::new(&subject).size(19.0).strong().color(NAVY));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&mail.header.from_name).strong());
                        ui.label(RichText::new(format!("<{}>", mail.header.from_addr)).color(MUTED));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(format_date(mail.header.timestamp, true)).color(MUTED).size(12.0)));
                    });
                    ui.label(RichText::new(format!("{}: {}", self.t("Para"), mail.header.to)).color(MUTED).size(12.0));
                    let Some(body) = &mail.body else {
                        ui.separator();
                        ui.label(RichText::new(self.t("Cargando…")).color(MUTED));
                        return;
                    };
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for (code, icon, label) in [(0u8, "↩", "Responder"), (1, "↩", "Responder a todos"), (2, "➡", "Reenviar"), (3, "🗑", "Eliminar")] {
                            if ui.button(format!("{icon} {}", self.t(label))).clicked() {
                                wanted = Some((index, code));
                            }
                        }
                        if ui.button(format!("📄 {}", self.t("Imprimir"))).clicked() {
                            print = Some(index);
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for a in body.attachments.iter().filter(|a| a.cid.is_none()) {
                            ui.label(RichText::new(format!("📎 {} ({})", a.name, human_size(a.data.len()))).size(12.0).color(MUTED));
                        }
                    });
                    ui.separator();
                    if body.html.is_some() && cfg!(windows) && !mail.web_failed {
                        // Con formato: el visor ocupa el resto de la ventana.
                        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                        html_rect = Some(rect);
                    } else {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            linked_text(ui, &body.text);
                        });
                    }
                });
                if let Some(rect) = html_rect {
                    mail.show_html(ctx, rect, remote);
                }
            });
        }
        if let Some(mail) = print.and_then(|i| windows.get(i)) {
            if let Some(body) = &mail.body {
                self.print_message(&mail.header, body);
            }
        }
        if let Some((index, code)) = wanted {
            if let Some((account, h, Some(b))) = windows.get(index).map(|m| (m.account, m.header.clone(), m.body.clone())) {
                match code {
                    0 => self.reply_to(account, &h, &b, false),
                    1 => self.reply_to(account, &h, &b, true),
                    2 => self.forward(account, &h, &b),
                    _ => {
                        if self.demo {
                            self.messages.retain(|m| m.uid != h.uid || m.folder != h.folder);
                        } else {
                            self.send(account, Cmd::Delete(h.folder.clone(), h.uid));
                        }
                        keep[index] = false;
                    }
                }
            }
        }
        let mut keep = keep.into_iter();
        windows.retain(|_| keep.next().unwrap_or(true));
        // Las abiertas durante este fotograma se conservan.
        windows.append(&mut self.windows);
        self.windows = windows;
    }

    /// Abre el mensaje en el navegador con sus imágenes incrustadas y el diálogo de imprimir.
    fn print_message(&mut self, h: &Header, b: &Body) {
        let meta = [(self.t("De"), format!("{} <{}>", h.from_name, h.from_addr)), (self.t("Para"), b.to.clone()), (self.t("CC"), b.cc.clone()), (self.t("Enviado"), format_date(h.timestamp, true))];
        let html = b.html.as_ref().map(|html| {
            let mut html = html.clone();
            for image in quote_inline(b) {
                html = html.replace(&format!("cid:{}", image.cid), &format!("data:{};base64,{}", image.mime, mail::base64_text(&image.data)));
            }
            html
        });
        self.open_page(&h.subject, &meta, html.as_deref(), &b.text);
    }

    /// La firma que le toca a un mensaje enviado desde esa cuenta.
    fn signature(&self, account: usize) -> Option<Signature> {
        let account = &self.boxes.get(account)?.account;
        let text = account.signature.trim();
        match account.signature_kind() {
            SignatureKind::Cofi => Some(signature::cofi(account)),
            SignatureKind::Text if !text.is_empty() => Some(Signature { html: format!("<div style=\"font-family:'Segoe UI',Arial,sans-serif;font-size:13px;color:#444;margin-top:14px\">{}</div>", text.lines().map(signature::escape).collect::<Vec<_>>().join("<br>")), plain: format!("-- \n{text}"), inline: Vec::new() }),
            SignatureKind::Html if !text.is_empty() => Some(Signature { html: format!("<div style=\"margin-top:14px\">{text}</div>"), plain: mail::clean_text(&html2text::from_read(text.as_bytes(), 100)), inline: Vec::new() }),
            _ => None,
        }
    }

    /// Guarda las direcciones (remitente y destinatarios) de esos mensajes que aún no se conocían.
    fn learn(&mut self, headers: &[Header]) {
        let mut added = false;
        let mut add = |contacts: &mut Vec<String>, name: &str, addr: &str| {
            let lower = addr.trim().to_lowercase();
            if lower.is_empty() || !lower.contains('@') || contacts.len() >= 5000 || contacts.iter().any(|c| c.to_lowercase().contains(&lower)) {
                return;
            }
            let name = name.replace([',', ';', '<', '>', '"'], " ");
            let name = name.trim();
            contacts.push(if name.is_empty() || name.eq_ignore_ascii_case(&lower) { addr.trim().to_string() } else { format!("{name} <{}>", addr.trim()) });
            added = true;
        };
        for h in headers {
            add(&mut self.contacts, &h.from_name, &h.from_addr);
            for to in h.to.split(',') {
                add(&mut self.contacts, "", to);
            }
        }
        if added && !self.demo {
            save_contacts(&self.contacts);
        }
    }

    /// El mensaje original en HTML con su cabecera (De, Enviado, Para, Asunto), para citarlo como Outlook.
    fn quote_html(&self, h: &Header, b: &Body) -> Option<String> {
        let html = b.html.as_ref()?;
        let esc = signature::escape;
        Some(format!(
            "<div style=\"font-family:'Segoe UI',Arial,sans-serif;font-size:13px;color:#333\"><b>{}:</b> {} &lt;{}&gt;<br><b>{}:</b> {}<br><b>{}:</b> {}<br><b>{}:</b> {}</div><br>{html}",
            self.t("De"),
            esc(&h.from_name),
            esc(&h.from_addr),
            self.t("Enviado"),
            format_date(h.timestamp, true),
            self.t("Para"),
            esc(&b.to),
            self.t("Asunto"),
            esc(&h.subject)
        ))
    }

    /// Pasa el borrador abierto a la ventana de redactar.
    fn compose_from_draft(&mut self) {
        let (Some(h), Some(b)) = (self.selected_header().cloned(), self.body.clone()) else { return };
        let from = self.current.as_ref().map(|(account, _)| *account).unwrap_or(0);
        let out = Outgoing { to: b.to.clone(), cc: b.cc.clone(), subject: h.subject.clone(), body: b.text.clone(), body_html: b.html.clone(), ..Outgoing::default() };
        self.compose = Some(Compose { from, out, draft: Some((h.folder.clone(), h.uid)), ..Compose::default() });
    }

    fn is_drafts(&self, folder: &str) -> bool {
        self.current.as_ref().and_then(|(account, _)| self.boxes.get(*account)).is_some_and(|b| b.folders.iter().any(|f| f.raw == folder && f.kind == FolderKind::Drafts))
    }

    fn is_selected(&self, h: &Header) -> bool {
        self.selected == Some(h.uid) && self.selected_folder == h.folder
    }

    /// Abre el mensaje (o el borrador) como página en el navegador, de donde también se imprime.
    /// La página prohíbe los scripts: el HTML de un correo no se ejecuta.
    fn open_page(&mut self, title: &str, meta: &[(&str, String)], html: Option<&str>, text: &str) {
        let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let rows: String = meta.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("<tr><td style=\"color:#666;padding-right:12px\">{}</td><td>{}</td></tr>", esc(k), esc(v))).collect();
        // Solo corre el script propio (el que abre el diálogo de imprimir): lleva una marca que el correo no conoce.
        let nonce = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) ^ (std::process::id() as u128) << 64);
        let content = match html {
            Some(html) => html.to_string(),
            None => format!("<pre style=\"white-space:pre-wrap;font:14px/1.5 sans-serif\">{}</pre>", esc(text)),
        };
        let page = format!("<!doctype html><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'nonce-{nonce}'; object-src 'none'\"><title>{t}</title><script nonce=\"{nonce}\">window.addEventListener('load',function(){{setTimeout(function(){{window.print()}},500)}})</script><div style=\"font:14px sans-serif;border-bottom:1px solid #ccc;margin-bottom:14px;padding-bottom:10px\"><h2 style=\"margin:0 0 8px\">{t}</h2><table>{rows}</table></div>{content}", t = esc(title));
        let dir = std::env::temp_dir().join("cofi-correo");
        let path = dir.join("mensaje.html");
        let result = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, page)).map_err(|e| e.to_string()).and_then(|()| open::that(&path).map_err(|e| e.to_string()));
        if let Err(e) = result {
            self.error = Some(e);
        }
    }

    fn save_accounts(&mut self) {
        self.cfg.accounts = self.boxes.iter().map(|b| b.account.clone()).collect();
        if !self.demo {
            if let Err(e) = self.cfg.save() {
                self.error = Some(e);
            }
        }
    }

    fn close_folder(&mut self) {
        self.current = None;
        self.messages.clear();
        self.selected = None;
        self.body = None;
    }

    fn folder_label(&self, folder: &Folder) -> String {
        match folder.kind {
            FolderKind::Inbox => self.t("Bandeja de entrada").to_string(),
            FolderKind::Sent => self.t("Enviados").to_string(),
            FolderKind::Drafts => self.t("Borradores").to_string(),
            FolderKind::Trash => self.t("Papelera").to_string(),
            FolderKind::Junk => self.t("Correo no deseado").to_string(),
            FolderKind::Archive => self.t("Archivo de correo").to_string(),
            FolderKind::Other => folder.display.rsplit(['/', '.']).next().unwrap_or(&folder.display).to_string(),
        }
    }

    fn selected_header(&self) -> Option<&Header> {
        let uid = self.selected?;
        self.messages.iter().find(|h| h.uid == uid && h.folder == self.selected_folder)
    }

    fn poll(&mut self) {
        let mut events = Vec::new();
        for (i, mailbox) in self.boxes.iter().enumerate() {
            while let Ok(event) = mailbox.rx.try_recv() {
                events.push((i, event));
            }
        }
        for (i, event) in events {
            let here = self.current.as_ref().is_some_and(|(account, _)| *account == i);
            if !matches!(event, Event::Connecting | Event::Connected(_) | Event::SearchProgress(..) | Event::Unseen(_) | Event::Notice(_) | Event::Push) {
                self.boxes[i].pending = self.boxes[i].pending.saturating_sub(1);
            }
            match event {
                Event::SearchProgress(done, total) => {
                    // Anulada: lo que siga llegando de esa búsqueda se ignora.
                    if here && self.search.is_some() {
                        self.search = Some((done, total));
                    }
                }
                Event::SearchResults(query, mut list) => {
                    self.learn(&list);
                    if here && self.search.is_some() {
                        // A lo que da el servidor se suma lo que ya casaba en la carpeta abierta, sin repetir.
                        let needle = query.to_lowercase();
                        if !self.search_results {
                            for h in &self.messages {
                                let matches = h.subject.to_lowercase().contains(&needle) || h.from_name.to_lowercase().contains(&needle) || h.from_addr.to_lowercase().contains(&needle);
                                if matches && !list.iter().any(|x| x.uid == h.uid && x.folder == h.folder) {
                                    list.push(h.clone());
                                }
                            }
                        }
                        list.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
                        self.search = None;
                        self.search_results = true;
                        self.messages = list;
                        self.selected = None;
                        self.body = None;
                    }
                }
                Event::Unseen(count) => {
                    let before = self.boxes[i].unseen.replace(count);
                    if before.is_some_and(|b| count > b) {
                        self.notice = Some("Correo nuevo");
                        if !self.cfg.mute {
                            new_mail_sound();
                        }
                        self.ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
                    }
                }
                Event::Notice(text) => self.error = Some(text),
                Event::Push => {
                    // Algo cambió en la bandeja de entrada: se actualiza el contador y, si está abierta, la lista.
                    self.send(i, Cmd::Unseen);
                    let inbox = self.current.clone().filter(|(account, folder)| *account == i && self.boxes[i].folders.iter().any(|f| &f.raw == folder && f.kind == FolderKind::Inbox));
                    if let (Some((_, folder)), false, None) = (inbox, self.search_results, self.search) {
                        self.send(i, Cmd::OpenFolder(folder));
                    }
                }
                Event::Connecting => {
                    self.boxes[i].connecting = true;
                    self.boxes[i].connected = false;
                }
                Event::Connected(folders) => {
                    self.boxes[i].connecting = false;
                    self.boxes[i].connected = true;
                    // Se vuelve a abrir la carpeta que había; si no hay ninguna abierta, la primera de esta cuenta.
                    let open = match &self.current {
                        Some((account, folder)) if *account == i => Some(folder.clone()).filter(|f| folders.iter().any(|x| &x.raw == f)),
                        Some(_) => None,
                        None => folders.first().map(|f| f.raw.clone()),
                    };
                    // Enviados se lee una vez por conexión, solo para aprender direcciones usadas.
                    let sent = folders.iter().find(|f| f.kind == FolderKind::Sent).map(|f| f.raw.clone()).filter(|f| open.as_ref() != Some(f));
                    self.boxes[i].folders = folders;
                    if let Some(folder) = open {
                        self.current = Some((i, folder.clone()));
                        self.send(i, Cmd::OpenFolder(folder));
                    } else if here {
                        self.close_folder();
                    }
                    if let Some(sent) = sent {
                        self.send(i, Cmd::OpenFolder(sent));
                    }
                    self.send(i, Cmd::Unseen);
                }
                Event::Messages(folder, list) => {
                    self.learn(&list);
                    if self.current.as_ref().is_some_and(|(account, f)| *account == i && f == &folder) {
                        self.messages = list;
                        self.search_results = false;
                        let kept: Vec<(String, u32)> = self.marked.iter().filter(|(f, u)| self.messages.iter().any(|h| &h.folder == f && h.uid == *u)).cloned().collect();
                        self.marked = kept;
                        if self.selected.is_some_and(|uid| !self.messages.iter().any(|h| h.uid == uid)) {
                            self.selected = None;
                            self.body = None;
                        }
                    }
                }
                Event::Body(body) => {
                    for window in self.windows.iter_mut().filter(|w| w.body.is_none() && w.header.uid == body.uid) {
                        window.body = Some((*body).clone());
                    }
                    if here && self.selected == Some(body.uid) {
                        let folder = self.selected_folder.clone();
                        if let Some(h) = self.messages.iter_mut().find(|h| h.uid == body.uid && h.folder == folder) {
                            h.seen = true;
                        }
                        self.body = Some(*body);
                        self.images_ready = false;
                        if std::mem::take(&mut self.draft_wanted) {
                            self.compose_from_draft();
                        }
                    }
                }
                Event::Deleted(folder, uid) => {
                    if here {
                        self.messages.retain(|h| h.uid != uid || h.folder != folder);
                        if self.selected == Some(uid) && self.selected_folder == folder {
                            self.selected = None;
                            self.body = None;
                        }
                    }
                }
                Event::Sent => {
                    // El borrador del que salía el mensaje ya no hace falta.
                    if let Some((folder, uid)) = self.compose.take().and_then(|c| c.draft) {
                        self.send(i, Cmd::Delete(folder, uid));
                    }
                    self.notice = Some("Enviado.");
                }
                Event::Error(e) => {
                    if let Some(c) = &mut self.compose {
                        c.sending = false;
                    }
                    self.boxes[i].connecting = false;
                    if here {
                        self.search = None;
                    }
                    self.error = Some(format!("{}: {e}", self.boxes[i].account.email));
                }
            }
        }
    }

    fn quote(&self, header: &Header, body: &Body) -> String {
        let when = format_date(header.timestamp, true);
        let quoted: String = body.text.lines().map(|l| format!("> {l}\n")).collect();
        format!("\n\n{when}, {} {}:\n{quoted}", header.from_name, self.t("escribió"))
    }

    /// Abre la redacción con la respuesta a ese mensaje.
    fn reply_to(&mut self, from: usize, h: &Header, b: &Body, all: bool) {
        let own = self.boxes.get(from).map(|b| b.account.email.to_lowercase()).unwrap_or_default();
        let to = if b.reply_to.is_empty() { h.from_addr.clone() } else { b.reply_to.clone() };
        let cc = if all {
            let others: Vec<&str> = b.to.split(", ").chain(b.cc.split(", ")).filter(|a| !a.is_empty() && a.to_lowercase() != own && !to.contains(*a)).collect();
            others.join(", ")
        } else {
            String::new()
        };
        let subject = if h.subject.to_lowercase().starts_with("re:") { h.subject.clone() } else { format!("Re: {}", h.subject) };
        let out = Outgoing { to, cc, subject, bcc: String::new(), receipt: false, signature: None, body: String::new(), body_html: None, quote: self.quote(h, b).trim_start().to_string(), quote_html: self.quote_html(h, b), quote_inline: quote_inline(b), in_reply_to: b.message_id.clone(), references: b.references.clone(), attachments: Vec::new() };
        self.compose = Some(Compose { from, out, ..Compose::default() });
    }

    /// Abre la redacción con ese mensaje reenviado.
    fn forward(&mut self, from: usize, h: &Header, b: &Body) {
        let intro = format!("\n\n-------- {} --------\n{}: {} <{}>\n{}: {}\n\n{}", self.t("Mensaje reenviado"), self.t("De"), h.from_name, h.from_addr, self.t("Asunto"), h.subject, b.text);
        let out = Outgoing { subject: format!("Fwd: {}", h.subject), quote: intro.trim_start().to_string(), quote_html: self.quote_html(h, b), quote_inline: quote_inline(b), attachments: b.attachments.iter().filter(|a| b.html.is_none() || a.cid.is_none()).map(|a| (a.name.clone(), a.data.clone())).collect(), ..Outgoing::default() };
        self.compose = Some(Compose { from, out, ..Compose::default() });
    }

    fn apply(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Compose => {
                let from = self.current.as_ref().map(|(account, _)| *account).unwrap_or(0);
                self.notice = None;
                self.compose = Some(Compose { from, ..Compose::default() });
            }
            Action::Reply { all } => {
                let (Some(h), Some(b)) = (self.selected_header().cloned(), self.body.clone()) else { return };
                let from = self.current.as_ref().map(|(account, _)| *account).unwrap_or(0);
                self.reply_to(from, &h, &b, all);
            }
            Action::Forward => {
                let (Some(h), Some(b)) = (self.selected_header().cloned(), self.body.clone()) else { return };
                let from = self.current.as_ref().map(|(account, _)| *account).unwrap_or(0);
                self.forward(from, &h, &b);
            }
            Action::Delete if self.marked.len() > 1 || (self.selected.is_none() && !self.marked.is_empty()) => {
                for (folder, uid) in self.marked.clone() {
                    self.apply(Action::DeleteMsg(folder, uid), ctx);
                }
                self.marked.clear();
            }
            Action::MarkUnread if self.marked.len() > 1 || (self.selected.is_none() && !self.marked.is_empty()) => self.apply(Action::BulkSeen(false), ctx),
            Action::BulkSeen(seen) => {
                let Some(account) = self.current.as_ref().map(|(a, _)| *a) else { return };
                // Sin selección múltiple, vale el mensaje abierto.
                let mut targets = self.marked.clone();
                if targets.is_empty() {
                    targets.extend(self.selected.map(|uid| (self.selected_folder.clone(), uid)));
                }
                let mut by_folder: Vec<(String, Vec<u32>)> = Vec::new();
                for (folder, uid) in targets {
                    if let Some(h) = self.messages.iter_mut().find(|h| h.uid == uid && h.folder == folder) {
                        h.seen = seen;
                    }
                    match by_folder.iter_mut().find(|(f, _)| f == &folder) {
                        Some((_, uids)) => uids.push(uid),
                        None => by_folder.push((folder, vec![uid])),
                    }
                }
                if !self.demo {
                    for (folder, uids) in by_folder {
                        self.send(account, Cmd::SeenMany(folder, uids, seen));
                    }
                }
            }
            Action::Label(folder, uid, label, on) => {
                let Some(account) = self.current.as_ref().map(|(a, _)| *a) else { return };
                if let Some(h) = self.messages.iter_mut().find(|h| h.uid == uid && h.folder == folder) {
                    h.labels.retain(|l| *l != label);
                    if on {
                        h.labels.push(label);
                    }
                }
                if !self.demo {
                    self.send(account, Cmd::SetLabel(folder, uid, label, on));
                }
            }
            Action::EditDraft(folder, uid) => {
                if self.selected == Some(uid) && self.selected_folder == folder && self.body.is_some() {
                    self.compose_from_draft();
                } else {
                    self.apply(Action::OpenMessage(folder, uid), ctx);
                    self.draft_wanted = !self.demo;
                }
            }
            Action::NewFolder => self.new_folder = Some(String::new()),
            Action::ToggleMarked(folder, uid) => {
                let key = (folder, uid);
                match self.marked.iter().position(|k| k == &key) {
                    Some(i) => {
                        self.marked.remove(i);
                    }
                    None => self.marked.push(key.clone()),
                }
                self.anchor = Some(key);
            }
            Action::SetMarked(keys) => self.marked = keys,
            Action::Delete => {
                if let Some(uid) = self.selected {
                    let folder = self.selected_folder.clone();
                    self.apply(Action::DeleteMsg(folder, uid), ctx);
                }
            }
            Action::MarkUnread => {
                if let Some(uid) = self.selected {
                    let folder = self.selected_folder.clone();
                    self.apply(Action::SetSeen(folder, uid, false), ctx);
                }
            }
            Action::DeleteMsg(folder, uid) => {
                let Some(account) = self.current.as_ref().map(|(a, _)| *a) else { return };
                if self.demo {
                    self.messages.retain(|h| h.uid != uid || h.folder != folder);
                    if self.selected == Some(uid) {
                        self.selected = None;
                        self.body = None;
                    }
                } else {
                    self.send(account, Cmd::Delete(folder, uid));
                }
            }
            Action::SetSeen(folder, uid, seen) => {
                let Some(account) = self.current.as_ref().map(|(a, _)| *a) else { return };
                let Some(h) = self.messages.iter_mut().find(|h| h.uid == uid && h.folder == folder) else { return };
                h.seen = seen;
                if !seen && self.selected == Some(uid) && self.selected_folder == folder {
                    self.selected = None;
                    self.body = None;
                }
                if !self.demo {
                    self.send(account, Cmd::SetSeen(folder, uid, seen));
                }
            }
            Action::Move(folder, uid, dest) => {
                if let Some(account) = self.current.as_ref().map(|(a, _)| *a).filter(|_| !self.demo && folder != dest) {
                    self.send(account, Cmd::Move(folder, uid, dest));
                }
            }
            Action::Search => {
                let query = self.filter.trim().to_string();
                let account = self.current.as_ref().map(|(a, _)| *a);
                if let (false, Some(account)) = (query.is_empty() || self.demo || self.search.is_some(), account) {
                    self.search = Some((0, 0));
                    self.error = None;
                    self.search_cancel = Default::default();
                    self.send(account, Cmd::Search(query, self.search_cancel.clone()));
                }
            }
            Action::CancelSearch => {
                if self.search.take().is_some() {
                    self.search_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            Action::CloseSearch => {
                self.search_results = false;
                self.filter.clear();
                if let Some((account, folder)) = self.current.clone() {
                    self.apply(Action::OpenFolder(account, folder), ctx);
                }
            }
            Action::Print => {
                if let (Some(h), Some(b)) = (self.selected_header().cloned(), self.body.clone()) {
                    self.print_message(&h, &b);
                }
            }
            Action::OpenWindow(folder, uid) => {
                let Some(header) = self.messages.iter().find(|h| h.uid == uid && h.folder == folder).cloned() else { return };
                let loaded = self.body.clone().filter(|_| self.selected == Some(uid) && self.selected_folder == folder);
                let fetch = loaded.is_none() && !self.demo;
                self.next_window += 1;
                // La marca: el número de la ventana en binario, escrito con dos caracteres de ancho cero.
                let mark: String = (0..16).map(|bit| if self.next_window >> bit & 1 == 1 { '\u{200C}' } else { '\u{200B}' }).collect();
                let subject = if header.subject.is_empty() { self.t("(sin asunto)").to_string() } else { header.subject.clone() };
                self.windows.push(OpenMail {
                    account: self.current.as_ref().map(|(a, _)| *a).unwrap_or(0),
                    id: self.next_window,
                    title: format!("{subject}{mark}"),
                    header,
                    body: loaded,
                    #[cfg(windows)]
                    web: None,
                    web_failed: false,
                });
                if let (true, Some(account)) = (fetch, self.current.as_ref().map(|(a, _)| *a)) {
                    self.send(account, Cmd::FetchBody(folder, uid));
                }
            }
            Action::CheckUpdate => {
                self.error = None;
                self.notice = None;
                self.check_update(true);
            }
            Action::Refresh => {
                if self.demo {
                    return;
                }
                self.error = None;
                // Las cuentas caídas se vuelven a conectar; la carpeta abierta se vuelve a leer.
                let mut ask = None;
                for (i, mailbox) in self.boxes.iter_mut().enumerate() {
                    if !mailbox.connected && !mailbox.connecting {
                        if mailbox.password.is_empty() {
                            ask.get_or_insert((Some(i), mailbox.account.clone(), String::new()));
                        } else {
                            mailbox.connect();
                        }
                    }
                }
                if self.account_dialog.is_none() {
                    self.account_dialog = ask;
                }
                if let Some((account, folder)) = self.current.clone() {
                    if self.boxes.get(account).is_some_and(|b| b.connected) {
                        self.send(account, Cmd::OpenFolder(folder));
                    }
                }
            }
            Action::OpenFolder(account, folder) => {
                self.current = Some((account, folder.clone()));
                self.selected = None;
                self.body = None;
                self.notice = None;
                self.search_results = false;
                self.marked.clear();
                self.anchor = None;
                if self.demo {
                    self.demo_messages(account, &folder);
                } else {
                    self.messages.clear();
                    self.send(account, Cmd::OpenFolder(folder));
                }
            }
            Action::OpenMessage(folder, uid) => {
                self.selected = Some(uid);
                self.selected_folder = folder.clone();
                self.marked = vec![(folder.clone(), uid)];
                self.show_remote = !self.cfg.block_remote;
                self.anchor = Some((folder.clone(), uid));
                self.body = None;
                self.images_ready = false;
                if self.demo {
                    self.demo_body(uid);
                } else if let Some(account) = self.current.as_ref().map(|(a, _)| *a) {
                    self.send(account, Cmd::FetchBody(folder, uid));
                }
            }
            Action::Account(index) => {
                self.account_dialog = Some(match index.and_then(|i| self.boxes.get(i).map(|b| (i, b))) {
                    Some((i, mailbox)) => (Some(i), mailbox.account.clone(), mailbox.password.clone()),
                    None => (None, Account { name: worker_name().unwrap_or_default(), ..Account::default() }, String::new()),
                });
            }
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    fn title_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("title").frame(egui::Frame::new().fill(NAVY).inner_margin(egui::Margin::symmetric(14, 8))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(logo) = &self.logo {
                    let size = logo.size_vec2();
                    ui.image((logo.id(), vec2(size.x * 26.0 / size.y, 26.0)));
                }
                ui.label(RichText::new(self.t("Correo")).color(Color32::WHITE).size(15.0));
                ui.add_space(24.0);
                let hint = self.t("Buscar en esta carpeta");
                ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(hint).desired_width(360.0));
                // La × borra lo escrito y, si había resultados del servidor, vuelve a la carpeta.
                if !self.filter.is_empty() && ui.add(egui::Button::new(RichText::new("×").color(Color32::WHITE).size(18.0)).frame(false)).on_hover_text(self.t("Borrar la búsqueda")).clicked() {
                    self.filter.clear();
                    self.clear_requested = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(mailbox) = self.current.as_ref().and_then(|(account, _)| self.boxes.get(*account)) {
                        ui.label(RichText::new(&mailbox.account.email).color(Color32::from_rgb(0xC9, 0xD9, 0xE2)).size(12.5));
                    }
                });
            });
        });
    }

    fn ribbon(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        egui::TopBottomPanel::top("ribbon").frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(10, 4))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button(RichText::new(self.t("Archivo")).color(ACCENT).strong(), |ui| {
                    for (i, mailbox) in self.boxes.iter().enumerate() {
                        if ui.button(format!("✉ {}", mailbox.account.email)).clicked() {
                            actions.push(Action::Account(Some(i)));
                            ui.close_menu();
                        }
                    }
                    if !self.boxes.is_empty() {
                        ui.separator();
                    }
                    if ui.add_enabled(!self.demo, egui::Button::new(self.t("Buscar actualizaciones"))).clicked() {
                        actions.push(Action::CheckUpdate);
                        ui.close_menu();
                    }
                    if ui.add_enabled(!self.demo && self.current.is_some(), egui::Button::new(self.t("Nueva carpeta…"))).clicked() {
                        actions.push(Action::NewFolder);
                        ui.close_menu();
                    }
                    if ui.add_enabled(!self.demo, egui::Button::new(self.t("Añadir cuenta…"))).clicked() {
                        actions.push(Action::Account(None));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(self.t("Salir")).clicked() {
                        actions.push(Action::Quit);
                        ui.close_menu();
                    }
                });
                for (tab, name) in [(Tab::Home, "Inicio"), (Tab::View, "Vista")] {
                    let text = if self.tab == tab { RichText::new(self.t(name)).strong().color(NAVY) } else { RichText::new(self.t(name)).color(MUTED) };
                    let response = ui.add(egui::Button::new(text).frame(false));
                    if self.tab == tab {
                        let r = response.rect;
                        ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(r.left() + 4.0, r.bottom() - 1.0), egui::pos2(r.right() - 4.0, r.bottom() + 2.0)), 1.5, ACCENT);
                    }
                    if response.clicked() {
                        self.tab = tab;
                    }
                }
            });
            ui.add_space(4.0);
            egui::Frame::new().fill(PANEL).corner_radius(8).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.set_min_height(78.0);
                ui.horizontal(|ui| match self.tab {
                    Tab::Home => {
                        let has = self.selected.is_some() && self.body.is_some();
                        let picked = self.selected.is_some() || !self.marked.is_empty();
                        self.group(ui, "Nuevo", 76.0, |app, ui| {
                            if app.big(ui, "✉", "Nuevo\ncorreo", true, true) {
                                actions.push(Action::Compose);
                            }
                        });
                        self.group(ui, "Responder", 244.0, |app, ui| {
                            if app.big(ui, "↩", "Responder", has, false) {
                                actions.push(Action::Reply { all: false });
                            }
                            if app.big(ui, "⮪", "Responder\na todos", has, false) {
                                actions.push(Action::Reply { all: true });
                            }
                            if app.big(ui, "➡", "Reenviar", has, false) {
                                actions.push(Action::Forward);
                            }
                        });
                        self.group(ui, "Organizar", 328.0, |app, ui| {
                            if app.big(ui, "✔", "Marcar\nleído", picked, false) {
                                actions.push(Action::BulkSeen(true));
                            }
                            if app.big(ui, "📄", "Imprimir", has, false) {
                                actions.push(Action::Print);
                            }
                            if app.big(ui, "🗑", "Eliminar", picked, false) {
                                actions.push(Action::Delete);
                            }
                            if app.big(ui, "📩", "Marcar\nno leído", picked, false) {
                                actions.push(Action::MarkUnread);
                            }
                        });
                        self.group(ui, "Sincronizar", 76.0, |app, ui| {
                            if app.big(ui, "🔄", "Enviar y\nrecibir", true, false) {
                                actions.push(Action::Refresh);
                            }
                        });
                    }
                    Tab::View => {
                        self.group(ui, "Imágenes", 210.0, |app, ui| {
                            let mut load = !app.cfg.block_remote;
                            let label = app.t("Cargar las imágenes remotas");
                            if ui.checkbox(&mut load, label).changed() {
                                app.cfg.block_remote = !load;
                                app.show_remote = load;
                                if !app.demo {
                                    let _ = app.cfg.save();
                                }
                            }
                        });
                        self.group(ui, "Avisos", 200.0, |app, ui| {
                            let mut sound = !app.cfg.mute;
                            let label = app.t("Sonido al llegar correo");
                            if ui.checkbox(&mut sound, label).changed() {
                                app.cfg.mute = !sound;
                                if sound {
                                    new_mail_sound();
                                }
                                if !app.demo {
                                    let _ = app.cfg.save();
                                }
                            }
                        });
                        self.group(ui, "Idioma", 110.0, |app, ui| {
                            let before = app.cfg.lang;
                            ui.vertical(|ui| {
                                ui.radio_value(&mut app.cfg.lang, Lang::Es, "Español");
                                ui.radio_value(&mut app.cfg.lang, Lang::En, "English");
                            });
                            if before != app.cfg.lang && !app.demo {
                                let _ = app.cfg.save();
                            }
                        });
                    }
                });
            });
            ui.add_space(2.0);
        });
    }

    /// Un grupo de la cinta: `width` es el ancho de sus controles; debajo va el nombre del grupo, centrado.
    fn group(&mut self, ui: &mut egui::Ui, name: &'static str, width: f32, add: impl FnOnce(&mut Self, &mut egui::Ui)) {
        ui.allocate_ui_with_layout(vec2(width, 80.0), Layout::top_down(Align::Center), |ui| {
            ui.allocate_ui_with_layout(vec2(width, 60.0), Layout::left_to_right(Align::Min), |ui| add(self, ui));
            ui.label(RichText::new(self.t(name)).size(11.0).color(MUTED));
        });
        ui.add(egui::Separator::default().vertical().spacing(10.0));
    }

    fn big(&self, ui: &mut egui::Ui, icon: &str, label: &'static str, enabled: bool, primary: bool) -> bool {
        let (rect, response) = ui.allocate_exact_size(vec2(76.0, 60.0), if enabled { Sense::click() } else { Sense::hover() });
        let painter = ui.painter_at(rect);
        if primary || (enabled && response.hovered()) {
            painter.rect_filled(rect, 6.0, ACCENT_SOFT);
        }
        let ink = if !enabled {
            Color32::from_rgb(0xB0, 0xB6, 0xBA)
        } else if primary {
            ACCENT
        } else {
            NAVY
        };
        painter.text(rect.center_top() + vec2(0.0, 4.0), Align2::CENTER_TOP, icon, FontId::proportional(22.0), ink);
        painter.text(rect.center_bottom() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, self.t(label), FontId::proportional(11.5), if enabled { INK } else { ink });
        response.clicked()
    }

    fn folders_panel(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        egui::SidePanel::left("folders").resizable(true).default_width(230.0).frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(8, 10))).show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt("folders").auto_shrink([false, false]).show(ui, |ui| {
                // Primero los grupos (por orden de aparición), cada uno plegable; después las cuentas sueltas.
                let mut groups: Vec<String> = Vec::new();
                for mailbox in &self.boxes {
                    let group = mailbox.account.group.trim();
                    if !group.is_empty() && !groups.iter().any(|g| g == group) {
                        groups.push(group.to_string());
                    }
                }
                for group in &groups {
                    egui::CollapsingHeader::new(RichText::new(group).strong().color(NAVY)).id_salt(("group", group)).default_open(true).show(ui, |ui| {
                        for index in 0..self.boxes.len() {
                            if self.boxes[index].account.group.trim() == group {
                                self.account_folders(ui, index, actions);
                            }
                        }
                    });
                }
                for index in 0..self.boxes.len() {
                    if self.boxes[index].account.group.trim().is_empty() {
                        self.account_folders(ui, index, actions);
                    }
                }
            });
        });
    }

    /// Una cuenta en el panel: su dirección (con un punto que dice si está conectada) y, plegables, sus carpetas.
    fn account_folders(&self, ui: &mut egui::Ui, index: usize, actions: &mut Vec<Action>) {
        let mailbox = &self.boxes[index];
        let current = self.current.as_ref().is_some_and(|(account, _)| *account == index);
        let dot = if mailbox.connected {
            Color32::from_rgb(0x2E, 0x9E, 0x5B)
        } else if mailbox.connecting {
            Color32::from_rgb(0xD9, 0xA4, 0x06)
        } else {
            Color32::from_rgb(0xB5, 0xBA, 0xBE)
        };
        let mut title = egui::text::LayoutJob::default();
        title.append("• ", 0.0, egui::TextFormat { font_id: FontId::proportional(16.0), color: dot, ..Default::default() });
        title.append(&mailbox.account.email, 0.0, egui::TextFormat { font_id: FontId::proportional(12.5), color: NAVY, ..Default::default() });
        egui::CollapsingHeader::new(title).id_salt(("account", index)).default_open(current || self.boxes.len() <= 2).show(ui, |ui| {
            for folder in &mailbox.folders {
                let active = current && self.current.as_ref().is_some_and(|(_, f)| f == &folder.raw);
                let icon = match folder.kind {
                    FolderKind::Inbox => "📥",
                    FolderKind::Sent => "📤",
                    FolderKind::Drafts => "📝",
                    FolderKind::Trash => "🗑",
                    FolderKind::Junk => "🚫",
                    FolderKind::Archive => "🗄",
                    FolderKind::Other => "📁",
                };
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                let painter = ui.painter_at(rect);
                if active {
                    painter.rect_filled(rect, 5.0, ACCENT_SOFT);
                    painter.rect_filled(egui::Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 1.5, ACCENT);
                } else if response.hovered() {
                    painter.rect_filled(rect, 5.0, Color32::from_rgb(0xEA, 0xEA, 0xEA));
                }
                let ink = if active { NAVY } else { INK };
                painter.text(rect.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, icon, FontId::proportional(14.0), ink);
                painter.text(rect.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, self.folder_label(folder), FontId::proportional(13.5), ink);
                if let (FolderKind::Inbox, Some(unseen)) = (folder.kind, mailbox.unseen.filter(|n| *n > 0)) {
                    painter.text(rect.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, unseen.to_string(), FontId::proportional(12.0), ACCENT);
                }
                if response.clicked() && !active {
                    actions.push(Action::OpenFolder(index, folder.raw.clone()));
                }
            }
        });
    }

    fn list_panel(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        egui::SidePanel::left("list").resizable(true).default_width(390.0).frame(egui::Frame::new().fill(Color32::WHITE)).show(ctx, |ui| {
            // Búsqueda en el servidor: el botón aparece al escribir; mientras busca, una barra de avance.
            if let Some((done, total)) = self.search {
                egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.label(RichText::new(self.t("Buscando en el servidor…")).size(12.0).color(MUTED));
                    let fraction = if total == 0 { 0.0 } else { done as f32 / total as f32 };
                    ui.horizontal(|ui| {
                        if ui.small_button(format!("× {}", self.t("Cancelar búsqueda"))).clicked() {
                            actions.push(Action::CancelSearch);
                        }
                        ui.add(egui::ProgressBar::new(fraction).text(format!("{done} / {total}")).animate(true));
                    });
                });
            } else if self.search_results {
                egui::Frame::new().fill(ACCENT_SOFT).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}: {}", self.t("Resultados del servidor"), self.messages.len())).color(NAVY));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button(format!("× {}", self.t("Cerrar"))).clicked() {
                                actions.push(Action::CloseSearch);
                            }
                        });
                    });
                });
            } else if !self.filter.trim().is_empty() {
                egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                    if ui.add_enabled(!self.demo, egui::Button::new(format!("🔍 {}", self.t("Buscar en el servidor")))).clicked() {
                        actions.push(Action::Search);
                    }
                });
            }
            let unread_label = self.t("Solo no leídos");
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.checkbox(&mut self.only_unread, unread_label);
                if self.marked.len() > 1 {
                    ui.label(RichText::new(format!("· {} {}", self.marked.len(), self.t("seleccionados"))).color(MUTED).size(12.0));
                }
            });
            // Los resultados del servidor ya vienen filtrados; el filtro local solo aplica a la carpeta.
            let needle = if self.search_results { String::new() } else { self.filter.trim().to_lowercase() };
            let only_unread = self.only_unread;
            let rows: Vec<&Header> = self.messages.iter().filter(|h| !only_unread || !h.seen || self.is_selected(h)).filter(|h| needle.is_empty() || h.subject.to_lowercase().contains(&needle) || h.from_name.to_lowercase().contains(&needle) || h.from_addr.to_lowercase().contains(&needle)).collect();
            if rows.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(self.t("No hay mensajes.")).color(MUTED)));
                return;
            }
            // Ctrl+A selecciona todo lo que se ve en la lista.
            if !ui.ctx().wants_keyboard_input() && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) {
                actions.push(Action::SetMarked(rows.iter().map(|h| (h.folder.clone(), h.uid)).collect()));
            }
            egui::ScrollArea::vertical().id_salt("list").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (row, h) in rows.iter().copied().enumerate() {
                    let marked = self.marked.iter().any(|(f, u)| f == &h.folder && *u == h.uid);
                    let active = self.is_selected(h) || marked;
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
                    let painter = ui.painter_at(rect);
                    if active {
                        painter.rect_filled(rect, 0.0, ACCENT_SOFT);
                    } else if response.hovered() {
                        painter.rect_filled(rect, 0.0, Color32::from_rgb(0xF3, 0xF7, 0xF9));
                    }
                    painter.line_segment([rect.left_bottom(), rect.right_bottom()], egui::Stroke::new(1.0_f32, Color32::from_rgb(0xEC, 0xEC, 0xEC)));
                    // La franja izquierda: un punto si está sin leer; al pulsarla cambia entre leído y no leído.
                    let strip = egui::Rect::from_min_size(rect.min, vec2(18.0, rect.height()));
                    let strip_response = ui.interact(strip, ui.id().with(("seen", &h.folder, h.uid)), Sense::click()).on_hover_text(self.t(if h.seen { "Marcar como no leído" } else { "Marcar como leído" }));
                    if !h.seen {
                        painter.circle_filled(strip.center(), 4.5, ACCENT);
                    } else if strip_response.hovered() {
                        painter.circle_stroke(strip.center(), 4.5, egui::Stroke::new(1.5_f32, ACCENT));
                    }
                    let x = rect.left() + 22.0;
                    let date = format_date(h.timestamp, false);
                    let date_rect = painter.text(egui::pos2(rect.right() - 10.0, rect.top() + 10.0), Align2::RIGHT_TOP, date, FontId::proportional(11.5), MUTED);
                    let text = ui.painter_at(egui::Rect::from_min_max(rect.min, egui::pos2(date_rect.left() - 8.0, rect.bottom())));
                    let strong = if h.seen { INK } else { NAVY };
                    let name_font = FontId::proportional(if h.seen { 13.5 } else { 14.0 });
                    text.text(egui::pos2(x, rect.top() + 8.0), Align2::LEFT_TOP, &h.from_name, name_font, strong);
                    let wide = ui.painter_at(egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - 10.0, rect.bottom())));
                    let subject = if h.subject.is_empty() { self.t("(sin asunto)") } else { h.subject.as_str() };
                    wide.text(egui::pos2(x, rect.top() + 28.0), Align2::LEFT_TOP, subject, FontId::proportional(13.0), if h.seen { MUTED } else { ACCENT });
                    // En resultados del servidor, la tercera línea dice además en qué carpeta está.
                    let third = if self.search_results { format!("{} · {}", mail::decode_mutf7(&h.folder), h.from_addr) } else { h.from_addr.clone() };
                    wide.text(egui::pos2(x, rect.top() + 45.0), Align2::LEFT_TOP, third, FontId::proportional(11.0), MUTED);
                    for (k, label) in h.labels.iter().enumerate() {
                        if let Some((_, color)) = LABELS.get(usize::from(*label).wrapping_sub(1)) {
                            painter.circle_filled(egui::pos2(rect.right() - 16.0 - 13.0 * k as f32, rect.bottom() - 14.0), 5.0, *color);
                        }
                    }
                    if strip_response.clicked() {
                        actions.push(Action::SetSeen(h.folder.clone(), h.uid, !h.seen));
                    } else if response.clicked() {
                        // Mayús: desde el último mensaje pulsado hasta este. Ctrl: añade o quita este.
                        let modifiers = ui.input(|i| i.modifiers);
                        if modifiers.shift {
                            let from = self.anchor.as_ref().and_then(|(f, u)| rows.iter().position(|x| &x.folder == f && x.uid == *u)).unwrap_or(row);
                            let (low, high) = (from.min(row), from.max(row));
                            actions.push(Action::SetMarked(rows[low..=high].iter().map(|x| (x.folder.clone(), x.uid)).collect()));
                        } else if modifiers.command {
                            actions.push(Action::ToggleMarked(h.folder.clone(), h.uid));
                        } else if !self.is_selected(h) || self.marked.len() > 1 {
                            actions.push(Action::OpenMessage(h.folder.clone(), h.uid));
                        }
                    }
                    if response.double_clicked() {
                        actions.push(Action::OpenWindow(h.folder.clone(), h.uid));
                    }
                    response.context_menu(|ui| {
                        // Con varios seleccionados, el menú actúa sobre todos ellos.
                        if marked && self.marked.len() > 1 {
                            let count = self.marked.len();
                            if ui.button(format!("{} ({count})", self.t("Marcar como leído"))).clicked() {
                                actions.push(Action::BulkSeen(true));
                                ui.close_menu();
                            }
                            if ui.button(format!("{} ({count})", self.t("Marcar como no leído"))).clicked() {
                                actions.push(Action::BulkSeen(false));
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button(format!("{} ({count})", self.t("Eliminar"))).clicked() {
                                actions.push(Action::Delete);
                                ui.close_menu();
                            }
                            return;
                        }
                        if ui.button(self.t("Abrir")).clicked() {
                            actions.push(Action::OpenMessage(h.folder.clone(), h.uid));
                            ui.close_menu();
                        }
                        if ui.button(self.t("Abrir en otra ventana")).clicked() {
                            actions.push(Action::OpenWindow(h.folder.clone(), h.uid));
                            ui.close_menu();
                        }
                        if ui.button(self.t(if h.seen { "Marcar como no leído" } else { "Marcar como leído" })).clicked() {
                            actions.push(Action::SetSeen(h.folder.clone(), h.uid, !h.seen));
                            ui.close_menu();
                        }
                        if self.is_drafts(&h.folder) && ui.button(self.t("Editar borrador")).clicked() {
                            actions.push(Action::EditDraft(h.folder.clone(), h.uid));
                            ui.close_menu();
                        }
                        ui.menu_button(self.t("Etiqueta"), |ui| {
                            for (n, (name, color)) in LABELS.iter().enumerate() {
                                let label = n as u8 + 1;
                                let on = h.labels.contains(&label);
                                let text = RichText::new(format!("{} {}", if on { "✔" } else { "    " }, self.t(name))).color(*color);
                                if ui.button(text).clicked() {
                                    actions.push(Action::Label(h.folder.clone(), h.uid, label, !on));
                                    ui.close_menu();
                                }
                            }
                        });
                        let folders = self.current.as_ref().and_then(|(account, _)| self.boxes.get(*account)).map(|b| b.folders.as_slice()).unwrap_or(&[]);
                        ui.menu_button(self.t("Mover a"), |ui| {
                            for folder in folders.iter().filter(|f| f.raw != h.folder) {
                                if ui.button(self.folder_label(folder)).clicked() {
                                    actions.push(Action::Move(h.folder.clone(), h.uid, folder.raw.clone()));
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.separator();
                        if ui.button(self.t("Eliminar")).clicked() {
                            actions.push(Action::DeleteMsg(h.folder.clone(), h.uid));
                            ui.close_menu();
                        }
                    });
                }
            });
        });
    }

    fn reader(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(24, 18))).show(ctx, |ui| {
            let Some(header) = self.selected_header().cloned() else {
                ui.add_space(60.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(self.t("Selecciona un mensaje para leerlo.")).color(MUTED).size(15.0)));
                return;
            };
            let subject = if header.subject.is_empty() { self.t("(sin asunto)").to_string() } else { header.subject.clone() };
            ui.label(RichText::new(subject).size(20.0).strong().color(NAVY));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&header.from_name).strong());
                ui.label(RichText::new(format!("<{}>", header.from_addr)).color(MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(format_date(header.timestamp, true)).color(MUTED).size(12.0)));
            });
            ui.label(RichText::new(format!("{}: {}", self.t("Para"), header.to)).color(MUTED).size(12.0));
            ui.add_space(6.0);
            ui.separator();
            let Some(body) = &self.body else {
                ui.add_space(12.0);
                ui.label(RichText::new(self.t("Cargando…")).color(MUTED));
                return;
            };
            let mut save: Option<usize> = None;
            if !body.attachments.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(self.t("Adjuntos")).size(12.0).color(MUTED));
                    for (i, a) in body.attachments.iter().enumerate() {
                        let label = format!("📎 {} ({})", a.name, human_size(a.data.len()));
                        if ui.button(label).on_hover_text(self.t("Guardar adjunto")).clicked() {
                            save = Some(i);
                        }
                    }
                });
                ui.separator();
            }
            // Con formato: el visor de HTML ocupa el resto del panel. Si no, el texto y las imágenes adjuntas.
            let can_format = body.html.is_some() && cfg!(windows) && !self.web_failed;
            let mut toggle_text = false;
            let mut ask_remote = false;
            if can_format {
                ui.horizontal(|ui| {
                    if ui.small_button(self.t(if self.text_mode { "Ver con formato" } else { "Ver como texto" })).clicked() {
                        toggle_text = true;
                    }
                    let has_remote = body.html.as_deref().is_some_and(|h| h.contains("http://") || h.contains("https://"));
                    if !self.text_mode && !self.show_remote && has_remote && ui.small_button(self.t("Mostrar imágenes remotas")).clicked() {
                        ask_remote = true;
                    }
                });
            }
            if can_format && !self.text_mode {
                let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                self.web_rect = Some(rect);
            } else {
            egui::ScrollArea::vertical().id_salt("body").auto_shrink([false, false]).show(ui, |ui| {
                linked_text(ui, &body.text);
                // Las imágenes adjuntas (y las incrustadas en el mensaje) se muestran debajo del texto.
                if !self.images_ready {
                    self.images_ready = true;
                    self.images.clear();
                    for (i, a) in body.attachments.iter().enumerate() {
                        let lower = a.name.to_lowercase();
                        let is_image = [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp"].iter().any(|ext| lower.ends_with(ext));
                        if !is_image || a.data.len() > 25_000_000 || self.images.len() >= 12 {
                            continue;
                        }
                        if let Ok(decoded) = image::load_from_memory(&a.data) {
                            let rgba = decoded.thumbnail(1600, 4000).to_rgba8();
                            let size = [rgba.width() as usize, rgba.height() as usize];
                            self.images.push(ui.ctx().load_texture(format!("adjunto-{i}"), egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), egui::TextureOptions::LINEAR));
                        }
                    }
                }
                for texture in &self.images {
                    let size = texture.size_vec2();
                    let width = size.x.min(ui.available_width());
                    ui.add_space(10.0);
                    ui.image((texture.id(), vec2(width, size.y * width / size.x)));
                }
            });
            }
            if toggle_text {
                self.text_mode = !self.text_mode;
            }
            if ask_remote {
                self.show_remote = true;
            }
            if let Some(i) = save {
                let a = &body.attachments[i];
                if let Some(path) = rfd::FileDialog::new().set_file_name(&a.name).save_file() {
                    if let Err(e) = std::fs::write(path, &a.data) {
                        self.error = Some(e.to_string());
                    }
                }
            }
        });
    }

    /// Lleva el visor de HTML al sitio que el panel de lectura le reservó, o lo esconde. Es una ventana
    /// hija que tapa lo que haya debajo, así que se esconde mientras hay un diálogo o un menú abierto.
    #[cfg(windows)]
    fn sync_web(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let covered = self.update_offer.is_some() || self.account_dialog.is_some() || self.new_folder.is_some() || ctx.memory(|m| m.any_popup_open());
        let (Some(rect), Some(body), false) = (self.web_rect, self.body.as_ref(), covered) else {
            if let Some(web) = &mut self.web {
                web.hide();
            }
            return;
        };
        if self.web.is_none() {
            match webpane::WebPane::new(frame) {
                Ok(web) => self.web = Some(web),
                Err(e) => {
                    self.web_failed = true;
                    self.error = Some(format!("No se pudo abrir el visor de HTML ({e}); los mensajes se muestran como texto."));
                    return;
                }
            }
        }
        let scale = ctx.pixels_per_point();
        let remote = self.show_remote;
        let key = (self.selected_folder.clone(), body.uid, remote);
        let px = [rect.min.x * scale, rect.min.y * scale, rect.width() * scale, rect.height() * scale];
        if let Some(web) = &mut self.web {
            if let Err(e) = web.show(px, &key, || mail::html_view(body, remote).unwrap_or_default()) {
                self.web_failed = true;
                web.hide();
                self.error = Some(format!("El visor de HTML falló ({e}); los mensajes se muestran como texto."));
            }
        }
    }

    #[cfg(not(windows))]
    fn sync_web(&mut self, _ctx: &egui::Context, _frame: &eframe::Frame) {
        // Solo hay visor en Windows; aquí el mensaje se muestra siempre como texto.
        let _ = (self.web_rect, self.show_remote);
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(12, 4))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let unread = self.messages.iter().filter(|h| !h.seen).count();
                ui.label(RichText::new(format!("{} {} · {} {}", self.messages.len(), self.t("mensajes"), unread, self.t("no leídos"))).size(12.0).color(MUTED));
                let mut dismiss = false;
                if let Some(error) = &self.error {
                    ui.separator();
                    ui.label(RichText::new(format!("⚠ {error}")).size(12.0).color(Color32::from_rgb(0xA8, 0x2A, 0x1A)));
                    dismiss = ui.small_button("×").clicked();
                }
                if dismiss {
                    self.error = None;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let text = if self.demo {
                        self.t("Modo de demostración: datos ficticios, sin conexión")
                    } else if let Some(notice) = self.notice {
                        self.t(notice)
                    } else if self.boxes.iter().any(|b| b.connecting) {
                        self.t("Conectando…")
                    } else if self.boxes.iter().any(|b| b.pending > 0) {
                        self.t("Sincronizando…")
                    } else if !self.boxes.is_empty() && self.boxes.iter().all(|b| b.connected) {
                        self.t("Conectado")
                    } else {
                        self.t("Sin conexión")
                    };
                    ui.label(RichText::new(format!("{APP_NAME} {VERSION}")).size(12.0).color(MUTED));
                    ui.separator();
                    ui.label(RichText::new(text).size(12.0).color(MUTED));
                    if !self.demo && self.boxes.iter().any(|b| b.connecting || b.pending > 0) {
                        ui.add(egui::Spinner::new().size(13.0));
                    }
                });
            });
        });
    }

    fn compose_window(&mut self, ctx: &egui::Context) {
        let Some(mut compose) = self.compose.take() else { return };
        // La firma sigue a la cuenta elegida en «Desde»; quitada por el usuario, no se vuelve a poner.
        if compose.no_signature {
            compose.out.signature = None;
            compose.signed_for = None;
            compose.signature_images.clear();
        } else if compose.signed_for != Some(compose.from) {
            compose.out.signature = self.signature(compose.from);
            compose.signed_for = Some(compose.from);
            compose.signature_images = compose.out.signature.iter().flat_map(|s| s.inline.iter()).filter_map(|image| {
                let rgba = image::load_from_memory(&image.data).ok()?.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                Some(ctx.load_texture(format!("firma-{}", image.cid), egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), egui::TextureOptions::LINEAR))
            }).collect();
        }
        let mut open = true;
        let mut send = false;
        let mut save_draft = false;
        // Redactar va en su propia ventana, que se mueve y se agranda como cualquier otra.
        let title = self.t("Mensaje nuevo");
        let mut dropped = Vec::new();
        let mut editor_rect = None;
        let english = self.cfg.lang == Lang::En;
        let mut warning = None;
        let viewport = egui::ViewportBuilder::default().with_title(title).with_inner_size([860.0, 720.0]).with_min_inner_size([560.0, 460.0]);
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("redactar"), viewport, |ctx, _class| {
            if ctx.input(|i| i.viewport().close_requested()) {
                open = false;
            }
            dropped = ctx.input(|i| i.raw.dropped_files.clone());
            egui::TopBottomPanel::bottom("compose-bottom").show_separator_line(false).frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(14, 10))).show(ctx, |ui| {
            // Lo citado va aparte: al enviar queda debajo de la firma.
            if !compose.out.quote.is_empty() {
                egui::CollapsingHeader::new(self.t("Texto citado")).id_salt("compose-quote").show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("compose-quote-scroll").max_height(140.0).show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut compose.out.quote).desired_width(f32::INFINITY).desired_rows(5));
                    });
                });
            }
            // La firma, tal como irá al final de lo escrito.
            if let Some(signature) = &compose.out.signature {
                ui.separator();
                ui.label(RichText::new(self.t("Firma que se añadirá:")).size(11.5).color(MUTED));
                ui.horizontal(|ui| {
                    if let Some(logo) = compose.signature_images.first() {
                        let size = logo.size_vec2();
                        ui.image((logo.id(), vec2(130.0, size.y * 130.0 / size.x)));
                        ui.add_space(6.0);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for (n, line) in signature.plain.lines().filter(|l| l.trim() != "--" && !l.contains("http")).take(6).enumerate() {
                            let text = RichText::new(line).size(if n == 0 { 13.5 } else { 11.5 }).color(if n == 0 { NAVY } else { MUTED });
                            ui.label(if n == 0 { text.strong() } else { text });
                        }
                    });
                    if let Some(qr) = compose.signature_images.get(1) {
                        ui.add_space(6.0);
                        ui.image((qr.id(), vec2(70.0, 70.0)));
                    }
                });
            }
            if compose.out.quote_html.is_some() {
                ui.label(RichText::new(self.t("Debajo irá el mensaje original, tal como llegó.")).size(11.5).color(MUTED));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let label = if compose.sending { self.t("Enviando…") } else { self.t("Enviar") };
                let button = egui::Button::new(RichText::new(format!("➡ {label}")).color(Color32::WHITE).strong()).fill(ACCENT);
                if ui.add_enabled(!compose.sending && !self.demo, button).clicked() {
                    send = true;
                }
                if ui.add_enabled(!compose.sending && !self.demo, egui::Button::new(self.t("Guardar borrador"))).clicked() {
                    save_draft = true;
                }
                let receipt = self.t("Pedir confirmación de lectura");
                ui.checkbox(&mut compose.out.receipt, receipt);
                let mut signed = !compose.no_signature;
                let label = self.t("Incluir la firma");
                if ui.checkbox(&mut signed, label).changed() {
                    compose.no_signature = !signed;
                }
            });
            });
            egui::CentralPanel::default().frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(14, 12))).show(ctx, |ui| {
            egui::Grid::new("compose-fields").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                if self.boxes.len() > 1 {
                    ui.label(self.t("Desde"));
                    let chosen = self.boxes.get(compose.from).map(|b| b.account.email.clone()).unwrap_or_default();
                    egui::ComboBox::from_id_salt("compose-from").selected_text(chosen).width(320.0).show_ui(ui, |ui| {
                        for (i, mailbox) in self.boxes.iter().enumerate() {
                            ui.selectable_value(&mut compose.from, i, &mailbox.account.email);
                        }
                    });
                    ui.end_row();
                }
                ui.label(self.t("Para"));
                if ui.add(egui::TextEdit::singleline(&mut compose.out.to).desired_width(f32::INFINITY)).has_focus() {
                    compose.field = 0;
                }
                ui.end_row();
                ui.label(self.t("CC"));
                if ui.add(egui::TextEdit::singleline(&mut compose.out.cc).desired_width(f32::INFINITY)).has_focus() {
                    compose.field = 1;
                }
                ui.end_row();
                ui.label("BCC");
                if ui.add(egui::TextEdit::singleline(&mut compose.out.bcc).desired_width(f32::INFINITY)).has_focus() {
                    compose.field = 2;
                }
                ui.end_row();
                ui.label(self.t("Asunto"));
                ui.add(egui::TextEdit::singleline(&mut compose.out.subject).desired_width(f32::INFINITY));
                ui.end_row();
            });
            // Direcciones conocidas que casan con lo último escrito en el campo de destinatarios activo.
            {
                let target = match compose.field {
                    1 => &mut compose.out.cc,
                    2 => &mut compose.out.bcc,
                    _ => &mut compose.out.to,
                };
                let cut = target.rfind([',', ';']).map(|i| i + 1).unwrap_or(0);
                let token = target[cut..].trim().to_lowercase();
                if token.chars().count() >= 2 {
                    let matches: Vec<String> = self.contacts.iter().filter(|c| c.to_lowercase().contains(&token) && !target.contains(c.as_str())).take(6).cloned().collect();
                    let mut pick = None;
                    if !matches.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for contact in &matches {
                                if ui.small_button(contact).clicked() {
                                    pick = Some(contact.clone());
                                }
                            }
                        });
                    }
                    if let Some(contact) = pick {
                        target.truncate(cut);
                        if cut > 0 {
                            target.push(' ');
                        }
                        target.push_str(&contact);
                        target.push_str(", ");
                    }
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("📄 {}", self.t("Imprimir"))).on_hover_text(self.t("Se abre en el navegador; imprime desde allí con Ctrl+P.")).clicked() {
                    let from = self.boxes.get(compose.from).map(|b| b.account.email.clone()).unwrap_or_default();
                    let meta = [(self.t("De"), from), (self.t("Para"), compose.out.to.clone()), (self.t("CC"), compose.out.cc.clone())];
                    let subject = compose.out.subject.clone();
                    let text = mail::plain_text(&compose.out);
                    // Con firma se ve como saldrá; sus imágenes van incrustadas en la página.
                    let unsigned = Signature::default();
                    let html = compose.out.signature.as_ref().or(compose.out.body_html.as_ref().map(|_| &unsigned)).map(|signature| {
                        let mut html = mail::html_text(&compose.out, signature);
                        for image in &signature.inline {
                            html = html.replace(&format!("cid:{}", image.cid), &format!("data:{};base64,{}", image.mime, mail::base64_text(&image.data)));
                        }
                        html
                    });
                    self.open_page(&subject, &meta, html.as_deref(), &text);
                }
                if ui.button(self.t("Adjuntar…")).on_hover_text(self.t("Puedes arrastrar archivos a esta ventana para adjuntarlos.")).clicked() {
                    if let Some(paths) = rfd::FileDialog::new().pick_files() {
                        for path in paths {
                            match std::fs::read(&path) {
                                Ok(data) => compose.out.attachments.push((path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "adjunto".into()), data)),
                                Err(e) => self.error = Some(e.to_string()),
                            }
                        }
                    }
                }
                let mut remove = None;
                for (i, (name, data)) in compose.out.attachments.iter().enumerate() {
                    if ui.button(format!("📎 {name} ({}) ×", human_size(data.len()))).clicked() {
                        remove = Some(i);
                    }
                }
                if let Some(i) = remove {
                    compose.out.attachments.remove(i);
                }
            });
            ui.add_space(4.0);
            if compose.rich() {
                // Con formato: el editor ocupa el resto de la ventana.
                let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
                editor_rect = Some(rect);
            } else {
                egui::ScrollArea::vertical().id_salt("compose-body").auto_shrink([false, false]).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut compose.out.body).desired_width(f32::INFINITY).desired_rows(12));
                });
            }
            });
            warning = compose.edit(ctx, editor_rect, title, english);
        });
        if let Some(name) = warning {
            self.error = Some(format!("{}: {name}", self.t("Demasiado grande para adjuntarlo")));
        }
        // Con el editor, enviar y guardar esperan un instante a que entregue lo último escrito.
        if (send || save_draft) && compose.rich() && compose.due.is_none() {
            compose.due = Some((std::time::Instant::now() + std::time::Duration::from_millis(350), save_draft));
            compose.sending = send;
            (send, save_draft) = (false, false);
            ctx.request_repaint_after(std::time::Duration::from_millis(360));
        } else if let Some((when, draft)) = compose.due {
            if std::time::Instant::now() >= when {
                compose.due = None;
                (send, save_draft) = (!draft, draft);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
        if save_draft {
            self.error = None;
            self.send(compose.from, Cmd::SaveDraft(Box::new(compose.out.clone())));
        }
        // Archivos soltados sobre la ventana mientras se redacta: se adjuntan.
        for file in dropped {
            let Some(path) = file.path else { continue };
            match std::fs::read(&path) {
                Ok(data) => compose.out.attachments.push((path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "adjunto".into()), data)),
                Err(e) => self.error = Some(e.to_string()),
            }
        }
        if send {
            compose.sending = true;
            self.error = None;
            self.notice = None;
            let recipients = Header { to: format!("{},{},{}", compose.out.to, compose.out.cc, compose.out.bcc).replace(';', ","), ..Header::default() };
            self.learn(&[recipients]);
            self.send(compose.from, Cmd::Send(Box::new(compose.out.clone())));
        }
        if open {
            self.compose = Some(compose);
        }
    }

    fn account_window(&mut self, ctx: &egui::Context) {
        let Some((index, mut account, mut password)) = self.account_dialog.take() else { return };
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        let mut remove = false;
        egui::Window::new(self.t("Cuenta de correo")).open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            let security = |ui: &mut egui::Ui, id: &str, value: &mut Security, plain: &str| {
                egui::ComboBox::from_id_salt(id).selected_text(match *value {
                    Security::Tls => "SSL/TLS",
                    Security::StartTls => "STARTTLS",
                    Security::None => plain,
                }).show_ui(ui, |ui| {
                    ui.selectable_value(value, Security::Tls, "SSL/TLS");
                    ui.selectable_value(value, Security::StartTls, "STARTTLS");
                    ui.selectable_value(value, Security::None, plain);
                });
            };
            let plain = self.t("Sin cifrar");
            egui::Grid::new("account-fields").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(self.t("Nombre"));
                ui.add(egui::TextEdit::singleline(&mut account.name).desired_width(300.0));
                ui.end_row();
                ui.label(self.t("Dirección de correo"));
                ui.add(egui::TextEdit::singleline(&mut account.email).desired_width(300.0));
                ui.end_row();
                ui.label(self.t("Usuario"));
                ui.add(egui::TextEdit::singleline(&mut account.user).desired_width(300.0).hint_text(account.email.clone()));
                ui.end_row();
                ui.label(self.t("Contraseña"));
                ui.add(egui::TextEdit::singleline(&mut password).password(true).desired_width(300.0));
                ui.end_row();
                ui.label(self.t("Servidor IMAP"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut account.imap_host).desired_width(170.0));
                    ui.add(egui::DragValue::new(&mut account.imap_port).range(1..=65535));
                    security(ui, "imap-sec", &mut account.imap_security, plain);
                });
                ui.end_row();
                ui.label(self.t("Servidor SMTP"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut account.smtp_host).desired_width(170.0));
                    ui.add(egui::DragValue::new(&mut account.smtp_port).range(1..=65535));
                    security(ui, "smtp-sec", &mut account.smtp_security, plain);
                });
                ui.end_row();
                ui.label(self.t("Grupo"));
                ui.add(egui::TextEdit::singleline(&mut account.group).desired_width(300.0).hint_text("CO-FI"));
                ui.end_row();
                ui.label(self.t("Cargo"));
                ui.add(egui::TextEdit::singleline(&mut account.role).desired_width(300.0).hint_text("Administrativa"));
                ui.end_row();
                ui.label(self.t("Firma"));
                let mut kind = account.signature_kind();
                let names = [(SignatureKind::Cofi, self.t("Firma de COFI")), (SignatureKind::Text, self.t("Texto")), (SignatureKind::Html, "HTML"), (SignatureKind::None, self.t("Sin firma"))];
                let chosen = names.iter().find(|(k, _)| *k == kind).map(|(_, n)| *n).unwrap_or("");
                egui::ComboBox::from_id_salt("signature-kind").selected_text(chosen).show_ui(ui, |ui| {
                    for (value, name) in names {
                        ui.selectable_value(&mut kind, value, name);
                    }
                });
                account.signature_kind = Some(kind);
                ui.end_row();
                ui.label("");
                match kind {
                    SignatureKind::Cofi => {
                        ui.label(RichText::new(self.t("La firma lleva el nombre, el cargo y el correo de esta cuenta.")).size(12.0).color(MUTED));
                    }
                    SignatureKind::Text | SignatureKind::Html => {
                        ui.add(egui::TextEdit::multiline(&mut account.signature).desired_width(300.0).desired_rows(4).code_editor());
                    }
                    SignatureKind::None => {}
                }
                ui.end_row();
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let mut filled = account.clone();
                if filled.user.trim().is_empty() {
                    filled.user = filled.email.clone();
                }
                let ready = filled.is_complete() && !password.is_empty();
                let button = egui::Button::new(RichText::new(self.t("Guardar y conectar")).color(Color32::WHITE).strong()).fill(ACCENT);
                if ui.add_enabled(ready, button).clicked() {
                    save = true;
                }
                if ui.button(self.t("Cancelar")).clicked() {
                    cancel = true;
                }
                if index.is_some() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new(self.t("Quitar cuenta")).color(Color32::from_rgb(0xA8, 0x2A, 0x1A))).clicked() {
                            remove = true;
                        }
                    });
                }
            });
        });
        if let (true, Some(i)) = (remove, index) {
            // Quitar la cuenta de este programa: no borra nada en el servidor. Su hilo termina al soltar el canal.
            if i < self.boxes.len() {
                self.boxes.remove(i);
                match self.current.clone() {
                    Some((account, _)) if account == i => self.close_folder(),
                    Some((account, folder)) if account > i => self.current = Some((account - 1, folder)),
                    _ => {}
                }
                self.compose = None;
                self.save_accounts();
            }
            return;
        }
        if save {
            if account.user.trim().is_empty() {
                account.user = account.email.clone();
            }
            self.error = None;
            if let Err(e) = store_password(&account.email, &password) {
                self.error = Some(e);
            }
            match index.filter(|i| *i < self.boxes.len()) {
                Some(i) => {
                    self.boxes[i].account = account;
                    self.boxes[i].password = password;
                    self.boxes[i].connect();
                }
                None => {
                    let mut mailbox = Mailbox::open(&self.ctx, account, password);
                    mailbox.connect();
                    self.boxes.push(mailbox);
                }
            }
            self.save_accounts();
        } else if open && !cancel {
            self.account_dialog = Some((index, account, password));
        }
    }

    fn folder_window(&mut self, ctx: &egui::Context) {
        let Some(mut name) = self.new_folder.take() else { return };
        let mut open = true;
        let mut create = false;
        let mut cancel = false;
        egui::Window::new(self.t("Nueva carpeta")).open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            let field = ui.add(egui::TextEdit::singleline(&mut name).desired_width(280.0));
            field.request_focus();
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                let button = egui::Button::new(RichText::new(self.t("Crear")).color(Color32::WHITE).strong()).fill(ACCENT);
                if ui.add_enabled(!name.trim().is_empty(), button).clicked() || (enter && !name.trim().is_empty()) {
                    create = true;
                }
                if ui.button(self.t("Cancelar")).clicked() {
                    cancel = true;
                }
            });
        });
        if create {
            if let Some(account) = self.current.as_ref().map(|(a, _)| *a) {
                self.error = None;
                self.send(account, Cmd::CreateFolder(name));
            }
        } else if open && !cancel {
            self.new_folder = Some(name);
        }
    }

    fn load_demo(&mut self) {
        let f = |raw: &str, kind| Folder { raw: raw.into(), display: raw.into(), kind };
        let ctx = self.ctx.clone();
        let mut office = Mailbox::open(&ctx, Account { name: "Oficina".into(), email: "oficina@ejemplo.es".into(), group: "EMPRESA".into(), ..Account::default() }, String::new());
        office.folders = vec![f("INBOX", FolderKind::Inbox), f("Borradores", FolderKind::Drafts), f("Enviados", FolderKind::Sent), f("Archivo", FolderKind::Archive), f("Spam", FolderKind::Junk), f("Papelera", FolderKind::Trash), f("Clientes", FolderKind::Other), f("Proveedores", FolderKind::Other)];
        office.connected = true;
        let mut support = Mailbox::open(&ctx, Account { name: "Soporte".into(), email: "soporte@ejemplo.es".into(), group: "EMPRESA".into(), ..Account::default() }, String::new());
        support.folders = vec![f("INBOX", FolderKind::Inbox), f("Enviados", FolderKind::Sent), f("Papelera", FolderKind::Trash), f("Averías", FolderKind::Other)];
        support.connected = true;
        self.boxes = vec![office, support];
        self.current = Some((0, "INBOX".into()));
        self.demo_messages(0, "INBOX");
        self.selected = Some(8);
        self.selected_folder = "INBOX".into();
        self.demo_body(8);
    }

    fn demo_messages(&mut self, account: usize, folder: &str) {
        let now = chrono::Local::now().timestamp();
        let own = self.boxes.get(account).map(|b| b.account.email.clone()).unwrap_or_default();
        let m = |uid: u32, name: &str, addr: &str, subject: &str, ago_hours: i64, seen: bool| Header { uid, folder: folder.to_string(), from_name: name.into(), from_addr: addr.into(), to: own.clone(), subject: subject.into(), timestamp: now - ago_hours * 3600, seen, flagged: false, labels: if uid == 7 { vec![1, 4] } else if uid == 5 { vec![2] } else { Vec::new() } };
        self.messages = if folder != "INBOX" {
            Vec::new()
        } else if account == 0 {
            vec![
                m(8, "Lucía Gallego", "lucia@ejemplo.es", "Plano de canalizaciones · Los Pinos", 1, false),
                m(7, "Avisos de red", "avisos@ejemplo.es", "Corte programado · nodo Norte", 2, false),
                m(6, "Pablo Navas", "pablo@ejemplo.es", "Re: Presupuesto material diciembre", 3, true),
                m(5, "Distribuciones Meridiano", "facturas@meridiano.example", "Factura 2026-1187", 26, false),
                m(4, "Inés Roldán", "ines.roldan@correo.example", "Cambio de titular del contrato", 29, true),
                m(3, "Administración de fincas", "admin@fincas.example", "Acta de la junta · acuerdo de fibra", 52, false),
                m(2, "Tomás Serrano", "tomas@ejemplo.es", "Turnos de guardia de diciembre", 55, true),
                m(1, "Soporte", "soporte@ejemplo.es", "Resumen semanal de incidencias", 80, true),
            ]
        } else {
            vec![m(21, "Marta Quiles", "marta.quiles@correo.example", "Sin conexión desde esta mañana", 2, false), m(20, "Julián Ortega", "julian@correo.example", "Cambio de router", 20, true)]
        };
    }

    fn demo_body(&mut self, uid: u32) {
        let text = if uid == 8 {
            "Hola:\n\nTe adjunto el plano que nos ha pasado el administrador de la comunidad. Según sus medidas, el recorrido troncal son unos 620 metros, pero conviene comprobarlo en la visita del lunes antes de cerrar la propuesta.\n\nTambién he dejado un comentario en el documento con la duda de las cajas de distribución. Si te parece, lo revisamos juntos mañana a primera hora.\n\nUn saludo,\nLucía"
        } else {
            "Mensaje de ejemplo del modo de demostración."
        };
        let attachments = if uid == 8 { vec![Attachment { name: "plano-canalizaciones.pdf".into(), data: vec![0; 1_800_000], cid: None }, Attachment { name: "mediciones.xlsx".into(), data: vec![0; 42_000], cid: None }] } else { Vec::new() };
        if let Some(h) = self.messages.iter_mut().find(|h| h.uid == uid) {
            h.seen = true;
        }
        self.body = Some(Body { uid, text: text.into(), to: "oficina@ejemplo.es".into(), attachments, ..Body::default() });
    }
}

/// Las imágenes incrustadas de un mensaje, para llevarlas con él al citarlo.
fn quote_inline(body: &Body) -> Vec<Inline> {
    if body.html.is_none() {
        return Vec::new();
    }
    let mime = |name: &str| {
        let lower = name.to_lowercase();
        if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
            "image/jpeg"
        } else if lower.ends_with(".gif") {
            "image/gif"
        } else if lower.ends_with(".webp") {
            "image/webp"
        } else {
            "image/png"
        }
    };
    body.attachments.iter().filter_map(|a| Some(Inline { cid: a.cid.clone()?, name: a.name.clone(), mime: mime(&a.name).into(), data: a.data.clone() })).collect()
}

fn format_date(timestamp: i64, long: bool) -> String {
    use chrono::TimeZone as _;
    let Some(when) = chrono::Local.timestamp_opt(timestamp, 0).single().filter(|_| timestamp > 0) else {
        return String::new();
    };
    if long {
        when.format("%d/%m/%Y %H:%M").to_string()
    } else if when.date_naive() == chrono::Local::now().date_naive() {
        when.format("%H:%M").to_string()
    } else {
        when.format("%d/%m/%y").to_string()
    }
}

fn human_size(bytes: usize) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0)
    } else {
        format!("{} KB", (bytes / 1000).max(1))
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.poll();
        self.poll_update(ctx);
        self.web_rect = None;
        let mut actions = Vec::new();
        // Supr elimina el mensaje seleccionado, salvo que se esté escribiendo en algún campo.
        if self.compose.is_none() && self.account_dialog.is_none() && self.new_folder.is_none() && !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            actions.push(Action::Delete);
        }
        // Cada tres minutos: cuántos sin leer hay en cada cuenta y, si no se está buscando, la carpeta abierta.
        let now = ctx.input(|i| i.time);
        if !self.demo && now - self.last_check > 180.0 {
            self.last_check = now;
            for i in 0..self.boxes.len() {
                if self.boxes[i].connected {
                    self.send(i, Cmd::Unseen);
                }
            }
            if let (false, None, Some((account, folder))) = (self.search_results, self.search, self.current.clone()) {
                if self.boxes.get(account).is_some_and(|b| b.connected && b.pending == 0) {
                    self.send(account, Cmd::OpenFolder(folder));
                }
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(20));
        self.title_bar(ctx);
        if std::mem::take(&mut self.clear_requested) {
            if self.search.is_some() {
                actions.push(Action::CancelSearch);
            }
            if self.search_results {
                actions.push(Action::CloseSearch);
            }
        }
        self.ribbon(ctx, &mut actions);
        self.status_bar(ctx);
        self.folders_panel(ctx, &mut actions);
        self.list_panel(ctx, &mut actions);
        self.reader(ctx);
        self.sync_web(ctx, frame);
        self.compose_window(ctx);
        self.account_window(ctx);
        self.folder_window(ctx);
        self.update_window(ctx);
        self.mail_windows(ctx);
        for action in actions {
            self.apply(action, ctx);
        }
    }
}

/// `--check HOST PORT USER PASSWORD [tls|starttls|none]`: prueba la conexión IMAP sin abrir la ventana y
/// escribe lo que encuentra. Sirve para diagnosticar una cuenta.
fn check(args: &[String]) -> i32 {
    let [host, port, user, password, rest @ ..] = args else {
        eprintln!("uso: cofi-correo --check HOST PUERTO USUARIO CONTRASEÑA [tls|starttls|none]");
        return 2;
    };
    let security = match rest.first().map(String::as_str) {
        Some("none") => Security::None,
        Some("starttls") => Security::StartTls,
        _ => Security::Tls,
    };
    let account = Account { email: user.clone(), user: user.clone(), imap_host: host.clone(), imap_port: port.parse().unwrap_or(993), imap_security: security, ..Account::default() };
    let (tx, worker_rx) = channel();
    let (worker_tx, rx) = channel();
    mail::spawn(worker_rx, worker_tx, || {});
    let _ = tx.send(Cmd::Connect(account, password.clone()));
    let mut inbox: Option<String> = None;
    let mut step = 0;
    loop {
        let Ok(event) = rx.recv_timeout(std::time::Duration::from_secs(30)) else {
            eprintln!("sin respuesta del servidor");
            return 1;
        };
        match event {
            Event::Connecting => println!("conectando a {host}:{port}…"),
            Event::Connected(folders) => {
                println!("conectado; {} carpetas:", folders.len());
                for f in &folders {
                    println!("  {:?}  {}", f.kind, f.display);
                }
                inbox = folders.iter().find(|f| f.kind == FolderKind::Inbox).map(|f| f.raw.clone());
                let Some(folder) = inbox.clone() else { return 1 };
                // Un sexto argumento es un texto que buscar en el servidor antes de seguir.
                if let Some(query) = rest.get(1) {
                    let _ = tx.send(Cmd::Search(query.clone(), Default::default()));
                }
                let _ = tx.send(Cmd::OpenFolder(folder));
            }
            Event::Messages(folder, list) => {
                println!("{folder}: {} mensajes", list.len());
                for h in list.iter().take(5) {
                    println!("  uid {} | {} <{}> | {} | leído: {}", h.uid, h.from_name, h.from_addr, h.subject, h.seen);
                }
                step += 1;
                let (Some(first), Some(folder)) = (list.first(), inbox.clone()) else { return 0 };
                match step {
                    1 => {
                        let _ = tx.send(Cmd::FetchBody(folder, first.uid));
                    }
                    2 => {
                        let _ = tx.send(Cmd::Delete(folder, first.uid));
                    }
                    _ => return 0,
                }
            }
            Event::Body(body) => {
                println!("cuerpo de uid {}: {} caracteres, {} adjuntos", body.uid, body.text.chars().count(), body.attachments.len());
                println!("  {}", body.text.lines().find(|l| !l.trim().is_empty()).unwrap_or(""));
                let Some(folder) = inbox.clone() else { return 1 };
                let _ = tx.send(Cmd::SetSeen(folder.clone(), body.uid, false));
                let _ = tx.send(Cmd::OpenFolder(folder));
            }
            Event::Deleted(_, uid) => {
                println!("eliminado uid {uid}");
                let Some(folder) = inbox.clone() else { return 1 };
                let _ = tx.send(Cmd::OpenFolder(folder));
            }
            Event::SearchProgress(done, total) => println!("buscando: carpeta {done} de {total}"),
            Event::SearchResults(query, list) => {
                println!("búsqueda «{query}»: {} resultados", list.len());
                for h in list.iter().take(5) {
                    println!("  {} | uid {} | {}", h.folder, h.uid, h.subject);
                }
            }
            Event::Push => println!("el servidor avisa de un cambio en la bandeja de entrada"),
            Event::Unseen(count) => println!("sin leer en la bandeja de entrada: {count}"),
            Event::Notice(text) => println!("aviso: {text}"),
            Event::Sent => {}
            Event::Error(e) => {
                eprintln!("error: {e}");
                return 1;
            }
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--check") {
        std::process::exit(check(&args[i + 1..]));
    }
    // `--send-test HOST PUERTO DE PARA`: envía un correo de prueba sin cifrar a un servidor SMTP local.
    if let Some(i) = args.iter().position(|a| a == "--send-test") {
        let [host, port, from, to, ..] = &args[i + 1..] else { std::process::exit(2) };
        let account = Account { name: "Prueba".into(), email: from.clone(), user: from.clone(), smtp_host: host.clone(), smtp_port: port.parse().unwrap_or(25), smtp_security: Security::None, ..Account::default() };
        let out = Outgoing { to: to.clone(), subject: "Prueba de envío · ñ á".into(), body: "Hola,\nesto es una prueba.".into(), attachments: vec![("nota.txt".into(), b"adjunto".to_vec())], ..Outgoing::default() };
        match mail::send_mail(&account, "", &out) {
            Ok(bytes) => println!("enviado ({} bytes)", bytes.len()),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // `--firma NOMBRE CARGO CORREO SALIDA.html`: escribe la firma de COFI de esa persona como página suelta.
    if let Some(i) = args.iter().position(|a| a == "--firma") {
        let [name, role, email, output, ..] = &args[i + 1..] else { std::process::exit(2) };
        let signature = signature::cofi(&Account { name: name.clone(), role: role.clone(), email: email.clone(), ..Account::default() });
        let mut html = signature.html;
        for image in &signature.inline {
            html = html.replace(&format!("cid:{}", image.cid), &format!("data:{};base64,{}", image.mime, mail::base64_text(&image.data)));
        }
        if let Err(e) = std::fs::write(output, format!("<!doctype html><meta charset=\"utf-8\"><body style=\"margin:16px\">{html}</body>")) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let demo = args.iter().any(|a| a == "--demo");
    let icon = image::load_from_memory(include_bytes!("../assets/icon-256.png")).ok().map(|img| {
        let rgba = img.to_rgba8();
        egui::IconData { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() }
    });
    let mut viewport = egui::ViewportBuilder::default().with_title(APP_NAME).with_inner_size([1360.0, 840.0]).with_min_inner_size([900.0, 560.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(APP_NAME, options, Box::new(move |cc| Ok(Box::new(App::new(cc, demo)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_addresses_in_a_text_message_are_found_without_the_sentence_punctuation() {
        assert_eq!(split_links("Revísalo aquí: https://olimpo.co-fi.es/fichaje/informe/Up_cR-K2x, gracias."), vec![("Revísalo aquí: ", false), ("https://olimpo.co-fi.es/fichaje/informe/Up_cR-K2x", true), (", gracias.", false)]);
        assert_eq!(split_links("(ver www.co-fi.es) y <http://a.example/b?c=1&d=2>"), vec![("(ver ", false), ("www.co-fi.es", true), (") y <", false), ("http://a.example/b?c=1&d=2", true), (">", false)]);
        assert_eq!(split_links("sin enlaces, ni awww.pega ni https:// a secas"), vec![("sin enlaces, ni awww.pega ni https:// a secas", false)]);
        assert_eq!(split_links(""), Vec::<(&str, bool)>::new());
    }
}
