//! COFI Correo: cliente de correo IMAP/SMTP con cinta de pestañas, de la suite ofimática de COFI.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod mail;
mod model;

use egui::{vec2, Align, Align2, Color32, FontId, Layout, RichText, Sense};
use model::*;
use std::sync::mpsc::{channel, Receiver, Sender};

const NAVY: Color32 = Color32::from_rgb(0x18, 0x40, 0x50);
const ACCENT: Color32 = Color32::from_rgb(0x14, 0x70, 0x9A);
const ACCENT_SOFT: Color32 = Color32::from_rgb(0xDD, 0xEE, 0xF6);
const MUTED: Color32 = Color32::from_rgb(0x66, 0x6E, 0x74);
const INK: Color32 = Color32::from_rgb(0x1E, 0x26, 0x2C);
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
        "Salir" => "Exit",
        "Nuevo\ncorreo" => "New\nemail",
        "Responder" => "Reply",
        "Responder\na todos" => "Reply\nall",
        "Reenviar" => "Forward",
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
}

impl Mailbox {
    fn open(ctx: &egui::Context, account: Account, password: String) -> Self {
        let (tx, worker_rx) = channel();
        let (worker_tx, rx) = channel();
        let wake = ctx.clone();
        mail::spawn(worker_rx, worker_tx, move || wake.request_repaint());
        Self { account, password, tx, rx, folders: Vec::new(), connected: false, connecting: false }
    }

    fn connect(&mut self) {
        self.connecting = true;
        let _ = self.tx.send(Cmd::Connect(self.account.clone(), self.password.clone()));
    }
}

enum Action {
    Compose,
    Reply { all: bool },
    Forward,
    Delete,
    MarkUnread,
    Refresh,
    OpenFolder(usize, String),
    OpenMessage(u32),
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
    body: Option<Body>,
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
        let logo = image::load_from_memory(include_bytes!("../assets/logo-blanco.png")).ok().map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), egui::TextureOptions::LINEAR)
        });
        let cfg = if demo { Config::default() } else { Config::load() };
        let mut app = Self {
            cfg,
            ctx: ctx.clone(),
            boxes: Vec::new(),
            current: None,
            messages: Vec::new(),
            selected: None,
            body: None,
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
                app.account_dialog = Some((None, Account::default(), String::new()));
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

    fn send(&self, account: usize, cmd: Cmd) {
        if let Some(mailbox) = self.boxes.get(account) {
            let _ = mailbox.tx.send(cmd);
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
        self.messages.iter().find(|h| h.uid == uid)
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
            match event {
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
                    self.boxes[i].folders = folders;
                    if let Some(folder) = open {
                        self.current = Some((i, folder.clone()));
                        self.send(i, Cmd::OpenFolder(folder));
                    } else if here {
                        self.close_folder();
                    }
                }
                Event::Messages(folder, list) => {
                    if self.current.as_ref().is_some_and(|(account, f)| *account == i && f == &folder) {
                        self.messages = list;
                        if self.selected.is_some_and(|uid| !self.messages.iter().any(|h| h.uid == uid)) {
                            self.selected = None;
                            self.body = None;
                        }
                    }
                }
                Event::Body(body) => {
                    if here && self.selected == Some(body.uid) {
                        if let Some(h) = self.messages.iter_mut().find(|h| h.uid == body.uid) {
                            h.seen = true;
                        }
                        self.body = Some(*body);
                    }
                }
                Event::Deleted(uid) => {
                    if here {
                        self.messages.retain(|h| h.uid != uid);
                        if self.selected == Some(uid) {
                            self.selected = None;
                            self.body = None;
                        }
                    }
                }
                Event::Sent => {
                    self.compose = None;
                    self.notice = Some("Enviado.");
                }
                Event::Error(e) => {
                    if let Some(c) = &mut self.compose {
                        c.sending = false;
                    }
                    self.boxes[i].connecting = false;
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
                let own = self.boxes.get(from).map(|b| b.account.email.to_lowercase()).unwrap_or_default();
                let to = if b.reply_to.is_empty() { h.from_addr.clone() } else { b.reply_to.clone() };
                let cc = if all {
                    let others: Vec<&str> = b.to.split(", ").chain(b.cc.split(", ")).filter(|a| !a.is_empty() && a.to_lowercase() != own && !to.contains(*a)).collect();
                    others.join(", ")
                } else {
                    String::new()
                };
                let subject = if h.subject.to_lowercase().starts_with("re:") { h.subject.clone() } else { format!("Re: {}", h.subject) };
                let out = Outgoing { to, cc, subject, body: self.quote(&h, &b), in_reply_to: b.message_id.clone(), references: b.references.clone(), attachments: Vec::new() };
                self.compose = Some(Compose { from, out, sending: false });
            }
            Action::Forward => {
                let (Some(h), Some(b)) = (self.selected_header().cloned(), self.body.clone()) else { return };
                let intro = format!("\n\n-------- {} --------\n{}: {} <{}>\n{}: {}\n\n{}", self.t("Mensaje reenviado"), self.t("De"), h.from_name, h.from_addr, self.t("Asunto"), h.subject, b.text);
                let out = Outgoing { subject: format!("Fwd: {}", h.subject), body: intro, attachments: b.attachments.iter().map(|a| (a.name.clone(), a.data.clone())).collect(), ..Outgoing::default() };
                let from = self.current.as_ref().map(|(account, _)| *account).unwrap_or(0);
                self.compose = Some(Compose { from, out, sending: false });
            }
            Action::Delete => {
                if let (Some((account, folder)), Some(uid)) = (self.current.clone(), self.selected) {
                    if self.demo {
                        self.messages.retain(|h| h.uid != uid);
                        self.selected = None;
                        self.body = None;
                    } else {
                        self.send(account, Cmd::Delete(folder, uid));
                    }
                }
            }
            Action::MarkUnread => {
                if let (Some((account, folder)), Some(uid)) = (self.current.clone(), self.selected) {
                    if let Some(h) = self.messages.iter_mut().find(|h| h.uid == uid) {
                        h.seen = false;
                    }
                    self.selected = None;
                    self.body = None;
                    self.send(account, Cmd::SetSeen(folder, uid, false));
                }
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
                if self.demo {
                    self.demo_messages(account, &folder);
                } else {
                    self.messages.clear();
                    self.send(account, Cmd::OpenFolder(folder));
                }
            }
            Action::OpenMessage(uid) => {
                self.selected = Some(uid);
                self.body = None;
                if self.demo {
                    self.demo_body(uid);
                } else if let Some((account, folder)) = self.current.clone() {
                    self.send(account, Cmd::FetchBody(folder, uid));
                }
            }
            Action::Account(index) => {
                self.account_dialog = Some(match index.and_then(|i| self.boxes.get(i).map(|b| (i, b))) {
                    Some((i, mailbox)) => (Some(i), mailbox.account.clone(), mailbox.password.clone()),
                    None => (None, Account::default(), String::new()),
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
                        let picked = self.selected.is_some();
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
                        self.group(ui, "Organizar", 160.0, |app, ui| {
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
        egui::SidePanel::left("folders").resizable(true).default_width(210.0).frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(8, 10))).show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt("folders").show(ui, |ui| {
                for (index, mailbox) in self.boxes.iter().enumerate() {
                    if index > 0 {
                        ui.add_space(10.0);
                    }
                    // Cabecera de la cuenta: su dirección y un punto que dice si está conectada.
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                    let painter = ui.painter_at(rect);
                    let dot = if mailbox.connected {
                        Color32::from_rgb(0x2E, 0x9E, 0x5B)
                    } else if mailbox.connecting {
                        Color32::from_rgb(0xD9, 0xA4, 0x06)
                    } else {
                        Color32::from_rgb(0xB5, 0xBA, 0xBE)
                    };
                    painter.circle_filled(rect.left_center() + vec2(10.0, 0.0), 4.0, dot);
                    painter.text(rect.left_center() + vec2(22.0, 0.0), Align2::LEFT_CENTER, &mailbox.account.email, FontId::proportional(12.5), NAVY);
                    for folder in &mailbox.folders {
                        let active = self.current.as_ref().is_some_and(|(account, f)| *account == index && f == &folder.raw);
                        let icon = match folder.kind {
                            FolderKind::Inbox => "📥",
                            FolderKind::Sent => "📤",
                            FolderKind::Drafts => "📝",
                            FolderKind::Trash => "🗑",
                            FolderKind::Junk => "🚫",
                            FolderKind::Archive => "🗄",
                            FolderKind::Other => "📁",
                        };
                        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                        let painter = ui.painter_at(rect);
                        if active {
                            painter.rect_filled(rect, 5.0, ACCENT_SOFT);
                            painter.rect_filled(egui::Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 1.5, ACCENT);
                        } else if response.hovered() {
                            painter.rect_filled(rect, 5.0, Color32::from_rgb(0xEA, 0xEA, 0xEA));
                        }
                        let ink = if active { NAVY } else { INK };
                        painter.text(rect.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, icon, FontId::proportional(14.0), ink);
                        painter.text(rect.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, self.folder_label(folder), FontId::proportional(13.5), ink);
                        if response.clicked() && !active {
                            actions.push(Action::OpenFolder(index, folder.raw.clone()));
                        }
                    }
                }
            });
        });
    }

    fn list_panel(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        egui::SidePanel::left("list").resizable(true).default_width(390.0).frame(egui::Frame::new().fill(Color32::WHITE)).show(ctx, |ui| {
            let needle = self.filter.trim().to_lowercase();
            let rows: Vec<&Header> = self.messages.iter().filter(|h| needle.is_empty() || h.subject.to_lowercase().contains(&needle) || h.from_name.to_lowercase().contains(&needle) || h.from_addr.to_lowercase().contains(&needle)).collect();
            if rows.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(self.t("No hay mensajes.")).color(MUTED)));
                return;
            }
            egui::ScrollArea::vertical().id_salt("list").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for h in rows {
                    let active = self.selected == Some(h.uid);
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
                    let painter = ui.painter_at(rect);
                    if active {
                        painter.rect_filled(rect, 0.0, ACCENT_SOFT);
                    } else if response.hovered() {
                        painter.rect_filled(rect, 0.0, Color32::from_rgb(0xF3, 0xF7, 0xF9));
                    }
                    if !h.seen {
                        painter.rect_filled(egui::Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, ACCENT);
                    }
                    painter.line_segment([rect.left_bottom(), rect.right_bottom()], egui::Stroke::new(1.0_f32, Color32::from_rgb(0xEC, 0xEC, 0xEC)));
                    let x = rect.left() + 14.0;
                    let date = format_date(h.timestamp, false);
                    let date_rect = painter.text(egui::pos2(rect.right() - 10.0, rect.top() + 10.0), Align2::RIGHT_TOP, date, FontId::proportional(11.5), MUTED);
                    let text = ui.painter_at(egui::Rect::from_min_max(rect.min, egui::pos2(date_rect.left() - 8.0, rect.bottom())));
                    let strong = if h.seen { INK } else { NAVY };
                    let name_font = FontId::proportional(if h.seen { 13.5 } else { 14.0 });
                    text.text(egui::pos2(x, rect.top() + 8.0), Align2::LEFT_TOP, &h.from_name, name_font, strong);
                    let wide = ui.painter_at(egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - 10.0, rect.bottom())));
                    let subject = if h.subject.is_empty() { self.t("(sin asunto)") } else { h.subject.as_str() };
                    wide.text(egui::pos2(x, rect.top() + 28.0), Align2::LEFT_TOP, subject, FontId::proportional(13.0), if h.seen { MUTED } else { ACCENT });
                    wide.text(egui::pos2(x, rect.top() + 45.0), Align2::LEFT_TOP, &h.from_addr, FontId::proportional(11.0), MUTED);
                    if response.clicked() && !active {
                        actions.push(Action::OpenMessage(h.uid));
                    }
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
            egui::ScrollArea::vertical().id_salt("body").auto_shrink([false, false]).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&body.text).size(14.0)).wrap().selectable(true));
            });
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

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(12, 4))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let unread = self.messages.iter().filter(|h| !h.seen).count();
                ui.label(RichText::new(format!("{} {} · {} {}", self.messages.len(), self.t("mensajes"), unread, self.t("no leídos"))).size(12.0).color(MUTED));
                let mut dismiss = false;
                if let Some(error) = &self.error {
                    ui.separator();
                    ui.label(RichText::new(format!("⚠ {error}")).size(12.0).color(Color32::from_rgb(0xA8, 0x2A, 0x1A)));
                    dismiss = ui.small_button("✕").clicked();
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
                    } else if !self.boxes.is_empty() && self.boxes.iter().all(|b| b.connected) {
                        self.t("Conectado")
                    } else {
                        self.t("Sin conexión")
                    };
                    ui.label(RichText::new(text).size(12.0).color(MUTED));
                });
            });
        });
    }

    fn compose_window(&mut self, ctx: &egui::Context) {
        let Some(mut compose) = self.compose.take() else { return };
        let mut open = true;
        let mut send = false;
        egui::Window::new(self.t("Mensaje nuevo")).open(&mut open).default_size([680.0, 520.0]).collapsible(false).show(ctx, |ui| {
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
                ui.add(egui::TextEdit::singleline(&mut compose.out.to).desired_width(f32::INFINITY));
                ui.end_row();
                ui.label(self.t("CC"));
                ui.add(egui::TextEdit::singleline(&mut compose.out.cc).desired_width(f32::INFINITY));
                ui.end_row();
                ui.label(self.t("Asunto"));
                ui.add(egui::TextEdit::singleline(&mut compose.out.subject).desired_width(f32::INFINITY));
                ui.end_row();
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(self.t("Adjuntar…")).clicked() {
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
                    if ui.button(format!("📎 {name} ({}) ✕", human_size(data.len()))).clicked() {
                        remove = Some(i);
                    }
                }
                if let Some(i) = remove {
                    compose.out.attachments.remove(i);
                }
            });
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut compose.out.body).desired_width(f32::INFINITY).desired_rows(16));
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let label = if compose.sending { self.t("Enviando…") } else { self.t("Enviar") };
                let button = egui::Button::new(RichText::new(format!("➡ {label}")).color(Color32::WHITE).strong()).fill(ACCENT);
                if ui.add_enabled(!compose.sending && !self.demo, button).clicked() {
                    send = true;
                }
            });
        });
        if send {
            compose.sending = true;
            self.error = None;
            self.notice = None;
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

    fn load_demo(&mut self) {
        let f = |raw: &str, kind| Folder { raw: raw.into(), display: raw.into(), kind };
        let ctx = self.ctx.clone();
        let mut office = Mailbox::open(&ctx, Account { name: "Oficina".into(), email: "oficina@ejemplo.es".into(), ..Account::default() }, String::new());
        office.folders = vec![f("INBOX", FolderKind::Inbox), f("Borradores", FolderKind::Drafts), f("Enviados", FolderKind::Sent), f("Archivo", FolderKind::Archive), f("Spam", FolderKind::Junk), f("Papelera", FolderKind::Trash), f("Clientes", FolderKind::Other), f("Proveedores", FolderKind::Other)];
        office.connected = true;
        let mut support = Mailbox::open(&ctx, Account { name: "Soporte".into(), email: "soporte@ejemplo.es".into(), ..Account::default() }, String::new());
        support.folders = vec![f("INBOX", FolderKind::Inbox), f("Enviados", FolderKind::Sent), f("Papelera", FolderKind::Trash), f("Averías", FolderKind::Other)];
        support.connected = true;
        self.boxes = vec![office, support];
        self.current = Some((0, "INBOX".into()));
        self.demo_messages(0, "INBOX");
        self.selected = Some(8);
        self.demo_body(8);
    }

    fn demo_messages(&mut self, account: usize, folder: &str) {
        let now = chrono::Local::now().timestamp();
        let own = self.boxes.get(account).map(|b| b.account.email.clone()).unwrap_or_default();
        let m = |uid: u32, name: &str, addr: &str, subject: &str, ago_hours: i64, seen: bool| Header { uid, from_name: name.into(), from_addr: addr.into(), to: own.clone(), subject: subject.into(), timestamp: now - ago_hours * 3600, seen, flagged: false };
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
        let attachments = if uid == 8 { vec![Attachment { name: "plano-canalizaciones.pdf".into(), data: vec![0; 1_800_000] }, Attachment { name: "mediciones.xlsx".into(), data: vec![0; 42_000] }] } else { Vec::new() };
        if let Some(h) = self.messages.iter_mut().find(|h| h.uid == uid) {
            h.seen = true;
        }
        self.body = Some(Body { uid, text: text.into(), to: "oficina@ejemplo.es".into(), attachments, ..Body::default() });
    }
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        let mut actions = Vec::new();
        self.title_bar(ctx);
        self.ribbon(ctx, &mut actions);
        self.status_bar(ctx);
        self.folders_panel(ctx, &mut actions);
        self.list_panel(ctx, &mut actions);
        self.reader(ctx);
        self.compose_window(ctx);
        self.account_window(ctx);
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
            Event::Deleted(uid) => {
                println!("eliminado uid {uid}");
                let Some(folder) = inbox.clone() else { return 1 };
                let _ = tx.send(Cmd::OpenFolder(folder));
            }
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
