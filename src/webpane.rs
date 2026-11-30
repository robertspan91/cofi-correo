//! El visor de HTML: un WebView2 hijo de la ventana, colocado sobre el panel de lectura.
//!
//! El correo es contenido ajeno, así que el visor tiene los scripts desactivados, la página lleva una
//! política que solo deja estilos e imágenes, y ningún enlace navega dentro: se abren en el navegador.

use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::raw_window_handle::HasWindowHandle;
use wry::WebViewBuilderExtWindows;

/// Carpeta, uid y si se muestran las imágenes remotas: lo que identifica lo que hay cargado.
pub type Key = (String, u32, bool);

/// El archivo temporal por el que pasan los mensajes demasiado grandes para cargarse como texto.
const PAGE_FILE: &str = "vista-cofi-correo.html";

pub struct WebPane {
    view: wry::WebView,
    bounds: [i32; 4],
    visible: bool,
    loaded: Option<Key>,
}

fn external(url: &str) {
    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:") {
        let _ = open::that(url);
    }
}

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
}

/// Una ventana de Windows por su identificador, para colgarle un visor.
struct Hwnd(std::num::NonZeroIsize);

impl HasWindowHandle for Hwnd {
    fn window_handle(&self) -> Result<wry::raw_window_handle::WindowHandle<'_>, wry::raw_window_handle::HandleError> {
        let raw = wry::raw_window_handle::RawWindowHandle::Win32(wry::raw_window_handle::Win32WindowHandle::new(self.0));
        // SAFETY: el identificador es el de una ventana de este proceso, recién encontrada por su título, y el
        // visor que se cuelga de ella se destruye al cerrar esa ventana.
        Ok(unsafe { wry::raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

impl WebPane {
    /// El visor para la ventana que tiene exactamente ese título. `None` si la ventana aún no existe.
    pub fn for_window_titled(title: &str) -> Option<Result<Self, String>> {
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `wide` es una cadena UTF-16 terminada en cero que vive durante la llamada; la clase nula
        // significa «cualquier clase».
        let found = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
        Some(Self::new(&Hwnd(std::num::NonZeroIsize::new(found)?)))
    }

    pub fn new<W: HasWindowHandle>(window: &W) -> Result<Self, String> {
        let view = wry::WebViewBuilder::new()
            .with_javascript_disabled()
            .with_visible(false)
            .with_devtools(false)
            // Siempre sobre blanco, aunque Windows esté en modo oscuro.
            .with_background_color((255, 255, 255, 255))
            .with_theme(wry::Theme::Light)
            .with_navigation_handler(|url| {
                // Solo carga el propio mensaje; cualquier otro destino va al navegador del usuario.
                if url.starts_with("about:") || url.starts_with("data:text/html") || url.contains(PAGE_FILE) {
                    return true;
                }
                external(&url);
                false
            })
            .with_new_window_req_handler(|url, _| {
                external(&url);
                wry::NewWindowResponse::Deny
            })
            .build_as_child(window)
            .map_err(|e| e.to_string())?;
        Ok(Self { view, bounds: [0; 4], visible: false, loaded: None })
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            let _ = self.view.set_visible(false);
        }
    }

    /// Coloca el visor en `px` (x, y, ancho y alto en píxeles físicos) y carga `html` si cambió el mensaje.
    pub fn show(&mut self, px: [f32; 4], key: &Key, html: impl FnOnce() -> String) -> Result<(), String> {
        if self.loaded.as_ref() != Some(key) {
            let page = html();
            // WebView2 no admite más de 2 MB como texto; lo grande pasa por un archivo temporal.
            if page.len() < 1_500_000 {
                self.view.load_html(&page).map_err(|e| e.to_string())?;
            } else {
                let dir = std::env::temp_dir().join("cofi-correo");
                let path = dir.join(PAGE_FILE);
                std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, page)).map_err(|e| e.to_string())?;
                let url = format!("file:///{}", path.to_string_lossy().replace('\\', "/").replace(' ', "%20"));
                self.view.load_url(&url).map_err(|e| e.to_string())?;
            }
            self.loaded = Some(key.clone());
        }
        let bounds = [px[0].round() as i32, px[1].round() as i32, px[2].round().max(1.0) as i32, px[3].round().max(1.0) as i32];
        if bounds != self.bounds {
            self.bounds = bounds;
            let rect = wry::Rect { position: PhysicalPosition::new(bounds[0], bounds[1]).into(), size: PhysicalSize::new(bounds[2] as u32, bounds[3] as u32).into() };
            self.view.set_bounds(rect).map_err(|e| e.to_string())?;
        }
        if !self.visible {
            self.visible = true;
            self.view.set_visible(true).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
