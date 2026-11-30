//! El actualizador: mira la última versión publicada en GitHub, descarga su instalador y lo lanza.

use std::path::{Path, PathBuf};

const LATEST: &str = "https://api.github.com/repos/robertspan91/cofi-correo/releases/latest";
/// Solo se descargan instaladores publicados en el propio repositorio.
const DOWNLOADS: &str = "https://github.com/robertspan91/cofi-correo/releases/download/";

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub version: String,
    pub url: String,
}

fn parts(version: &str) -> Vec<u32> {
    version.trim().trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// De la respuesta de GitHub, la versión publicada si es más nueva que `current` y trae instalador.
pub fn pick(json: &str, current: &str) -> Option<Update> {
    let release: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = release.get("tag_name")?.as_str()?.trim_start_matches('v').to_string();
    if parts(&version) <= parts(current) {
        return None;
    }
    let url = release.get("assets")?.as_array()?.iter().filter_map(|a| a.get("browser_download_url")?.as_str()).find(|u| u.starts_with(DOWNLOADS) && u.ends_with(".msi"))?;
    Some(Update { version, url: url.to_string() })
}

fn agent() -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    Ok(ureq::AgentBuilder::new().tls_connector(std::sync::Arc::new(tls)).timeout_connect(std::time::Duration::from_secs(15)).build())
}

pub fn check(current: &str) -> Result<Option<Update>, String> {
    let response = agent()?.get(LATEST).set("User-Agent", "cofi-correo").set("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?;
    Ok(pick(&response.into_string().map_err(|e| e.to_string())?, current))
}

pub fn download(update: &Update) -> Result<PathBuf, String> {
    if !update.url.starts_with(DOWNLOADS) {
        return Err("La descarga no viene del repositorio de COFI Correo.".into());
    }
    let dir = std::env::temp_dir().join("cofi-correo");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("cofi-correo-{}.msi", update.version.replace(|c: char| !c.is_ascii_alphanumeric() && c != '.', "")));
    let response = agent()?.get(&update.url).set("User-Agent", "cofi-correo").call().map_err(|e| e.to_string())?;
    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    std::io::copy(&mut response.into_reader(), &mut file).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Lanza el instalador descargado; el programa debe cerrarse a continuación para que pueda sustituirlo.
pub fn install(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("msiexec").arg("/i").arg(path).arg("/passive").spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("La actualización automática solo existe en Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, asset: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","assets":[{{"browser_download_url":"https://github.com/robertspan91/cofi-correo/releases/download/{tag}/notas.txt"}},{{"browser_download_url":"{asset}"}}]}}"#)
    }

    #[test]
    fn only_a_newer_release_with_an_installer_from_the_repository_is_offered() {
        let good = "https://github.com/robertspan91/cofi-correo/releases/download/v0.10.0/cofi-correo-0.10.0-windows-x64.msi";
        let offered = pick(&release("v0.10.0", good), "0.9.5").expect("0.10.0 is newer than 0.9.5");
        assert_eq!(offered.version, "0.10.0");
        assert_eq!(offered.url, good);
        assert_eq!(pick(&release("v0.9.5", good), "0.9.5"), None, "the same version is not an update");
        assert_eq!(pick(&release("v0.9.4", good), "0.9.5"), None, "an older one is not either");
        assert_eq!(pick(&release("v1.0.0", "https://example.com/cofi-correo.msi"), "0.9.5"), None, "an installer from elsewhere is refused");
        assert_eq!(pick("no es json", "0.9.5"), None);
    }
}
