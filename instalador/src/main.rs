//! El instalador de la suite de COFI: pregunta qué programas se quieren y el nombre del trabajador,
//! descarga el instalador más reciente de cada uno de su repositorio en GitHub y lo ejecuta.
//!
//! No lleva los programas dentro: siempre instala la última versión publicada.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui;
use egui::{vec2, Color32, RichText};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

const NAVY: Color32 = Color32::from_rgb(0x18, 0x40, 0x50);
const ACCENT: Color32 = Color32::from_rgb(0x14, 0x70, 0x9A);
const MUTED: Color32 = Color32::from_rgb(0x66, 0x6E, 0x74);
const PANEL: Color32 = Color32::from_rgb(0xF6, 0xF6, 0xF6);
const OK: Color32 = Color32::from_rgb(0x1B, 0x7A, 0x45);
const BAD: Color32 = Color32::from_rgb(0xB3, 0x26, 0x1E);
const TITLE: &str = "Instalador de COFI";

/// Uno de los programas de la suite.
struct Program {
    name: &'static str,
    about: &'static str,
    /// El repositorio de GitHub que publica sus versiones.
    repo: &'static str,
    /// Con lo que empieza el nombre de su instalador: `<stem>-<versión>-windows-x64.msi`.
    stem: &'static str,
    icon: &'static [u8],
    /// Su ejecutable, para saber si está abierto.
    exe: &'static str,
}

const PROGRAMS: [Program; 3] = [
    Program { name: "COFI Textos", about: "Procesador de textos (documentos, cartas, contratos)", repo: "robertspan91/wordcraft", stem: "wordcraft", exe: "wordcraft.exe", icon: include_bytes!("../assets/textos.png") },
    Program { name: "COFI Hojas", about: "Hoja de cálculo (tablas, cuentas, listados)", repo: "robertspan91/gridcraft", stem: "gridcraft", exe: "gridcraft.exe", icon: include_bytes!("../assets/hojas.png") },
    Program { name: "COFI Correo", about: "Correo electrónico", repo: "robertspan91/cofi-correo", stem: "cofi-correo", exe: "cofi-correo.exe", icon: include_bytes!("../assets/correo.png") },
];

/// Por dónde va la instalación de un programa.
#[derive(Clone, PartialEq, Debug)]
enum Step {
    Waiting,
    Looking,
    Downloading(u64, u64),
    Installing,
    Done(String),
    Failed(String),
}

/// La versión de una dirección `…/releases/tag/v1.2.3`, que es adonde GitHub lleva `…/releases/latest`.
fn version_from(url: &str, repo: &str) -> Option<String> {
    let tag = url.strip_prefix(&format!("https://github.com/{repo}/releases/tag/"))?;
    let version = tag.strip_prefix('v')?;
    let fine = !version.is_empty() && version.len() <= 32 && version.chars().all(|c| c.is_ascii_digit() || c == '.');
    fine.then(|| version.to_string())
}

/// De dónde se descarga el instalador de esa versión: siempre del propio repositorio.
fn installer_url(program: &Program, version: &str) -> String {
    format!("https://github.com/{}/releases/download/v{version}/{}-{version}-windows-x64.msi", program.repo, program.stem)
}

/// El nombre tal como se guarda: una línea, sin caracteres raros ni espacios de más.
fn clean_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(64).collect()
}

/// Donde los tres programas buscan el nombre del trabajador.
fn name_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("COFI").join("usuario.txt"))
}

fn saved_name() -> String {
    name_file().and_then(|path| std::fs::read_to_string(path).ok()).map(|text| clean_name(text.lines().next().unwrap_or_default())).unwrap_or_default()
}

fn save_name(name: &str) -> Result<(), String> {
    let path = name_file().ok_or("no se encontró la carpeta de configuración")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, format!("{name}\n")).map_err(|e| e.to_string())
}

fn agent() -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    Ok(ureq::AgentBuilder::new().tls_connector(Arc::new(tls)).timeout_connect(std::time::Duration::from_secs(20)).user_agent("cofi-instalador").build())
}

fn network(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(404, _) => "todavía no hay ninguna versión publicada".into(),
        ureq::Error::Status(code, _) => format!("GitHub respondió con el error {code}"),
        other => format!("no hay conexión con GitHub ({other})"),
    }
}

/// Descarga e instala un programa, contando por dónde va.
fn install(program: &Program, report: &dyn Fn(Step)) -> Result<String, String> {
    report(Step::Looking);
    let agent = agent()?;
    let latest = agent.get(&format!("https://github.com/{}/releases/latest", program.repo)).call().map_err(network)?;
    let version = version_from(latest.get_url(), program.repo).ok_or("todavía no hay ninguna versión publicada")?;
    let response = agent.get(&installer_url(program, &version)).call().map_err(network)?;
    let total = response.header("Content-Length").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let dir = std::env::temp_dir().join("cofi-instalador");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}-{version}.msi", program.stem));
    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut reader = response.into_reader();
    let mut buffer = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    loop {
        let read = reader.read(&mut buffer).map_err(|e| format!("la descarga se cortó ({e})"))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
        done += read as u64;
        report(Step::Downloading(done, total));
    }
    drop(file);
    if total != 0 && done != total {
        return Err("la descarga llegó incompleta".into());
    }
    if is_running(program.exe) {
        return Err(format!("{} está abierto. Ciérralo y pulsa Reintentar.", program.name));
    }
    report(Step::Installing);
    let log = dir.join(format!("{}.log", program.stem));
    let _ = std::fs::remove_file(&log);
    run_installer(&path, &log).map_err(|why| match std::fs::read(&log).ok().and_then(|bytes| failure_in_log(&log_text(&bytes))) {
        Some(detail) => format!("{why}.\n{detail}\nRegistro: {}", log.display()),
        None => why,
    })?;
    let _ = std::fs::remove_file(&path);
    Ok(version)
}

/// El registro de Windows Installer como texto: lo escribe en UTF-16 con marca de orden.
fn log_text(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Lo que el registro dice del fallo: los errores anotados y la acción que devolvió el fallo
/// («Return value 3»), que es la que hace terminar la instalación con el error 1603.
fn failure_in_log(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut found: Vec<String> = Vec::new();
    let mut add = |line: &str| {
        let line: String = line.chars().take(260).collect();
        if !found.contains(&line) && found.len() < 6 {
            found.push(line);
        }
    };
    for (index, line) in lines.iter().enumerate() {
        let is_error = line.starts_with("Error ") || line.contains(" -- Error ") || line.contains(": Error 0x") || line.contains("Product: ") && line.contains(" -- ");
        if is_error {
            add(line);
        } else if line.contains("Return value 3") {
            if let Some(before) = index.checked_sub(1).and_then(|i| lines.get(i)) {
                add(before);
            }
            add(line);
        }
    }
    (!found.is_empty()).then(|| found.join("\n"))
}

/// Si hay un proceso con ese nombre de ejecutable.
#[cfg(windows)]
fn is_running(exe: &str) -> bool {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("tasklist.exe").args(["/FI", &format!("IMAGENAME eq {exe}"), "/NH", "/FO", "CSV"]).creation_flags(CREATE_NO_WINDOW).output();
    output.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&exe.to_lowercase()))
}

#[cfg(not(windows))]
fn is_running(_exe: &str) -> bool {
    false
}

/// Ejecuta el instalador de Windows con su ventana de avance y espera a que acabe.
#[cfg(windows)]
fn run_installer(path: &Path, log: &Path) -> Result<(), String> {
    let status = std::process::Command::new("msiexec.exe").arg("/i").arg(path).args(["/passive", "/norestart", "/l*v"]).arg(log).status().map_err(|e| e.to_string())?;
    match status.code() {
        // 3010: instalado, pide reiniciar Windows.
        Some(0 | 3010) => Ok(()),
        Some(1602) => Err("se canceló la instalación".into()),
        Some(1618) => Err("Windows está instalando otra cosa; inténtalo de nuevo en un momento".into()),
        Some(code) => Err(format!("el instalador de Windows terminó con el error {code}")),
        None => Err("el instalador de Windows se interrumpió".into()),
    }
}

#[cfg(not(windows))]
fn run_installer(_path: &Path, _log: &Path) -> Result<(), String> {
    Err("los programas de COFI solo se instalan en Windows".into())
}

struct App {
    wanted: [bool; 3],
    name: String,
    steps: Arc<Mutex<[Step; 3]>>,
    running: bool,
    finished: bool,
    error: Option<String>,
    logo: Option<egui::TextureHandle>,
    icons: Vec<Option<egui::TextureHandle>>,
    demo: bool,
}

fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<egui::TextureHandle> {
    let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), egui::TextureOptions::LINEAR))
}

impl App {
    fn new(ctx: &egui::Context, demo: bool) -> Self {
        ctx.set_visuals(egui::Visuals::light());
        let steps = if demo {
            [Step::Done("0.18.112".into()), Step::Downloading(21_500_000, 48_000_000), Step::Waiting]
        } else {
            [Step::Waiting, Step::Waiting, Step::Waiting]
        };
        Self {
            wanted: [true; 3],
            name: if demo { "Carmen Ramos".into() } else { saved_name() },
            steps: Arc::new(Mutex::new(steps)),
            running: demo,
            finished: false,
            error: None,
            logo: texture(ctx, "logo", include_bytes!("../assets/logo-blanco.png")),
            icons: PROGRAMS.iter().map(|p| texture(ctx, p.name, p.icon)).collect(),
            demo,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        let name = clean_name(&self.name);
        if let Err(e) = save_name(&name) {
            self.error = Some(format!("No se pudo guardar el nombre: {e}"));
            return;
        }
        self.error = None;
        self.running = true;
        let (steps, wanted, ctx) = (self.steps.clone(), self.wanted, ctx.clone());
        std::thread::spawn(move || {
            // De uno en uno: Windows no instala dos cosas a la vez.
            for (index, program) in PROGRAMS.iter().enumerate().filter(|(index, _)| wanted[*index]) {
                let report = |step: Step| {
                    steps.lock().unwrap_or_else(PoisonError::into_inner)[index] = step;
                    ctx.request_repaint();
                };
                let result = install(program, &report);
                report(match result {
                    Ok(version) => Step::Done(version),
                    Err(why) => Step::Failed(why),
                });
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let steps = self.steps.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if self.running && !self.demo && (0..3).filter(|i| self.wanted[*i]).all(|i| matches!(steps[i], Step::Done(_) | Step::Failed(_))) {
            self.running = false;
            self.finished = true;
        }
        egui::TopBottomPanel::top("cabecera").frame(egui::Frame::new().fill(NAVY).inner_margin(egui::Margin::symmetric(18, 12))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(logo) = &self.logo {
                    let size = logo.size_vec2();
                    ui.image((logo.id(), vec2(size.x * 30.0 / size.y, 30.0)));
                    ui.add_space(10.0);
                }
                ui.label(RichText::new("Programas de oficina").size(17.0).color(Color32::WHITE));
            });
        });
        let megabytes = |bytes: u64| format!("{:.0} MB", bytes as f64 / 1_048_576.0);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(22, 16))).show(ctx, |ui| {
            let busy = self.running || self.finished;
            ui.label(RichText::new("¿Qué quieres instalar?").size(16.0).strong().color(NAVY));
            ui.add_space(6.0);
            for (index, program) in PROGRAMS.iter().enumerate() {
                egui::Frame::new().fill(Color32::WHITE).stroke(egui::Stroke::new(1.0, Color32::from_gray(0xD8))).corner_radius(6.0).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.add_enabled(!busy, egui::Checkbox::without_text(&mut self.wanted[index]));
                        if let Some(icon) = self.icons.get(index).and_then(Option::as_ref) {
                            ui.image((icon.id(), vec2(36.0, 36.0)));
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(RichText::new(program.name).size(15.0).strong().color(NAVY));
                            match &steps[index] {
                                Step::Waiting => {
                                    ui.label(RichText::new(program.about).size(12.0).color(MUTED));
                                }
                                Step::Looking => {
                                    ui.label(RichText::new("Buscando la última versión…").size(12.0).color(MUTED));
                                }
                                Step::Downloading(done, total) => {
                                    let fraction = if *total == 0 { 0.0 } else { *done as f32 / *total as f32 };
                                    let text = if *total == 0 { format!("Descargando… {}", megabytes(*done)) } else { format!("Descargando… {} de {}", megabytes(*done), megabytes(*total)) };
                                    ui.add(egui::ProgressBar::new(fraction.clamp(0.0, 1.0)).text(RichText::new(text).size(11.5)).desired_width(300.0).desired_height(16.0));
                                }
                                Step::Installing => {
                                    ui.label(RichText::new("Instalando… (puede salir una ventana de Windows)").size(12.0).color(ACCENT));
                                }
                                Step::Done(version) => {
                                    ui.label(RichText::new(format!("Instalado (versión {version})")).size(12.0).color(OK));
                                }
                                Step::Failed(why) => {
                                    ui.add(egui::Label::new(RichText::new(format!("No se pudo instalar: {why}")).size(12.0).color(BAD)).wrap().selectable(true));
                                    if why.contains("Registro: ") && ui.small_button("Copiar el detalle").clicked() {
                                        ctx.copy_text(format!("{}: {why}", program.name));
                                    }
                                }
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Nombre del trabajador").size(16.0).strong().color(NAVY));
            ui.label(RichText::new("Aparecerá como autor de los documentos y en la cuenta de correo.").size(12.0).color(MUTED));
            ui.add_space(4.0);
            ui.add_enabled(!busy, egui::TextEdit::singleline(&mut self.name).hint_text("Nombre y apellidos").desired_width(f32::INFINITY).font(egui::FontId::proportional(15.0)).margin(vec2(8.0, 6.0)));
            ui.add_space(14.0);
            if let Some(error) = &self.error {
                ui.label(RichText::new(error).color(BAD));
                ui.add_space(6.0);
            }
            ui.horizontal(|ui| {
                if self.finished {
                    let failed = (0..3).any(|i| self.wanted[i] && matches!(steps[i], Step::Failed(_)));
                    if ui.add(egui::Button::new(RichText::new("Cerrar").size(15.0).color(Color32::WHITE).strong()).fill(ACCENT).min_size(vec2(120.0, 36.0))).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if failed {
                        if ui.add(egui::Button::new(RichText::new("Reintentar").size(15.0)).min_size(vec2(120.0, 36.0))).clicked() {
                            // Solo lo que falló.
                            for i in 0..3 {
                                self.wanted[i] = self.wanted[i] && matches!(steps[i], Step::Failed(_));
                            }
                            self.finished = false;
                            self.start(ctx);
                        }
                    } else {
                        ui.label(RichText::new("Listo. Los programas están en el menú Inicio y en el escritorio.").color(OK));
                    }
                } else {
                    let ready = !self.running && self.wanted.contains(&true) && !clean_name(&self.name).is_empty();
                    let label = if self.running { "Instalando…" } else { "Instalar" };
                    if ui.add_enabled(ready, egui::Button::new(RichText::new(label).size(15.0).color(Color32::WHITE).strong()).fill(ACCENT).min_size(vec2(140.0, 36.0))).clicked() {
                        self.start(ctx);
                    }
                    if !self.running && clean_name(&self.name).is_empty() {
                        ui.label(RichText::new("Escribe el nombre para continuar.").size(12.0).color(MUTED));
                    } else if !self.running && !self.wanted.contains(&true) {
                        ui.label(RichText::new("Marca al menos un programa.").size(12.0).color(MUTED));
                    } else if self.running {
                        ui.label(RichText::new("No cierres esta ventana hasta que termine.").size(12.0).color(MUTED));
                    }
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let demo = std::env::args().any(|a| a == "--demo");
    let mut viewport = egui::ViewportBuilder::default().with_title(TITLE).with_inner_size([600.0, 520.0]).with_min_inner_size([560.0, 480.0]);
    if let Ok(icon) = image::load_from_memory(include_bytes!("../assets/icon-256.png")) {
        let rgba = icon.to_rgba8();
        viewport = viewport.with_icon(egui::IconData { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() });
    }
    eframe::run_native(TITLE, eframe::NativeOptions { viewport, ..Default::default() }, Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, demo)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_version_comes_from_where_github_redirects_and_only_from_the_programs_own_repository() {
        let correo = &PROGRAMS[2];
        assert_eq!(version_from("https://github.com/robertspan91/cofi-correo/releases/tag/v0.11.2", correo.repo).as_deref(), Some("0.11.2"));
        // Sin versiones publicadas GitHub lleva a la lista, no a una versión.
        assert_eq!(version_from("https://github.com/robertspan91/cofi-correo/releases", correo.repo), None);
        assert_eq!(version_from("https://github.com/otro/cofi-correo/releases/tag/v9.9.9", correo.repo), None);
        assert_eq!(version_from("https://github.com/robertspan91/cofi-correo/releases/tag/v1.0/../../x", correo.repo), None);
        assert_eq!(installer_url(correo, "0.11.2"), "https://github.com/robertspan91/cofi-correo/releases/download/v0.11.2/cofi-correo-0.11.2-windows-x64.msi");
    }

    #[test]
    fn a_failed_install_reports_what_its_log_says_went_wrong() {
        let log = "=== Verbose logging started ===\r\nAction start 11:20:01: InstallFiles.\r\nError 1306. Another application has exclusive access to the file 'C:\\x\\wordcraft.exe'.\r\nMSI (s) (A4:10) [11:20:03:100]: Product: COFI Textos -- Error 1306. Another application has exclusive access.\r\n\r\nCustomAction Foo returned actual error code 1603\r\nAction ended 11:20:03: InstallFiles. Return value 3.\r\nAction ended 11:20:03: INSTALL. Return value 3.\r\n";
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain(log.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(log_text(&utf16), log);
        let detail = failure_in_log(&log_text(&utf16)).expect("the log names the failure");
        assert!(detail.contains("Error 1306") && detail.contains("InstallFiles. Return value 3"), "{detail}");
        assert!(detail.contains("returned actual error code 1603"), "the line before the failing action is kept: {detail}");
        assert_eq!(failure_in_log("Action ended 11:20:03: INSTALL. Return value 1."), None);
    }

    #[test]
    fn the_name_is_saved_as_one_tidy_line() {
        assert_eq!(clean_name("  Carmen \t Ramos\r\nOtra línea "), "Carmen RamosOtra línea");
        assert_eq!(clean_name("   "), "");
        assert!(clean_name(&"a".repeat(200)).chars().count() <= 64);
    }
}
