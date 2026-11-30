//! La firma de COFI: la misma para todos, con el nombre, el cargo y el correo de cada cuenta.

use crate::model::{Account, Inline, Signature};

const PHONE: &str = "+34 956 031 234";
const WHATSAPP: &str = "+34 601 575 880";
const ADDRESS: &str = "Avda. de la Industria n.º 63 · 11130 Chiclana de la Frontera (Cádiz)";
const WEB: &str = "www.co-fi.es";
const PRIVACY_URL: &str = "https://www.protecciondedatosencadiz.com/grp/CO-FI/PPmail.pdf";
const LOGO: &[u8] = include_bytes!("../assets/firma-logo.png");
const BLUE: &str = "#1483b8";
const NAVY: &str = "#184050";

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Un código QR como PNG, con su margen blanco. `None` si el texto no cabe en un QR.
pub fn qr_png(data: &str) -> Option<Vec<u8>> {
    let code = qrcode::QrCode::new(data.as_bytes()).ok()?;
    let modules = code.width();
    let colors = code.to_colors();
    let (scale, margin) = (4usize, 2usize);
    let side = ((modules + 2 * margin) * scale) as u32;
    let mut image = image::GrayImage::from_pixel(side, side, image::Luma([255]));
    for (i, color) in colors.iter().enumerate() {
        if *color == qrcode::Color::Dark {
            let (x, y) = ((i % modules + margin) * scale, (i / modules + margin) * scale);
            for dy in 0..scale {
                for dx in 0..scale {
                    image.put_pixel((x + dx) as u32, (y + dy) as u32, image::Luma([0]));
                }
            }
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageLuma8(image).write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// La firma corporativa de la cuenta: logo, datos de contacto, QR a la web y aviso de privacidad breve.
pub fn cofi(account: &Account) -> Signature {
    let name = account.name.trim();
    let role = account.role.trim();
    let email = account.email.trim();
    let mut inline = vec![Inline { cid: "cofi-logo".into(), name: "cofi-logo.png".into(), mime: "image/png".into(), data: LOGO.to_vec() }];
    let qr = qr_png(&format!("https://{WEB}"));
    let qr_cell = match qr {
        Some(data) => {
            inline.push(Inline { cid: "cofi-qr".into(), name: "cofi-qr.png".into(), mime: "image/png".into(), data });
            format!("<td style=\"padding-left:14px;vertical-align:middle\"><img src=\"cid:cofi-qr\" width=\"78\" height=\"78\" alt=\"{WEB}\" style=\"display:block\"></td>")
        }
        None => String::new(),
    };
    let role_line = if role.is_empty() { String::new() } else { format!("<div style=\"font-size:12px;color:{BLUE}\">{}</div>", escape(role)) };
    let html = format!(
        "<table cellpadding=\"0\" cellspacing=\"0\" style=\"font-family:'Segoe UI',Arial,sans-serif;color:{NAVY};border-top:2px solid {BLUE};margin-top:14px;padding-top:10px\"><tr>\
<td style=\"padding-right:14px;vertical-align:middle\"><img src=\"cid:cofi-logo\" width=\"140\" alt=\"CO-FI\" style=\"display:block\"></td>\
<td style=\"border-left:1px solid #cfd8dc;padding-left:14px;vertical-align:middle;font-size:12px;line-height:1.45\">\
<div style=\"font-size:15px;font-weight:bold\">{name}</div>{role_line}\
<div>Tel. <a href=\"tel:{phone_link}\" style=\"color:{NAVY};text-decoration:none\">{PHONE}</a> · WhatsApp <a href=\"https://wa.me/{wa_link}\" style=\"color:{NAVY};text-decoration:none\">{WHATSAPP}</a></div>\
<div><a href=\"mailto:{email}\" style=\"color:{BLUE};text-decoration:none\">{email}</a> · <a href=\"https://{WEB}\" style=\"color:{BLUE};text-decoration:none\">{WEB}</a></div>\
<div style=\"color:#5f6b72\">{ADDRESS}</div></td>{qr_cell}</tr>\
<tr><td colspan=\"3\" style=\"padding-top:8px;font-size:9.5px;line-height:1.35;color:#7a858b;max-width:560px\">\
Responsable del tratamiento: CO-FI Telecomunicaciones. Finalidad: gestión de agenda y comunicaciones. Legitimación: interés legítimo o consentimiento del interesado. \
No se prevé cesión de datos. Puede acceder, rectificar, suprimir, limitar u oponerse al tratamiento y solicitar la portabilidad: \
<a href=\"{PRIVACY_URL}\" style=\"color:#7a858b\">política de privacidad</a>. \
Mensaje dirigido exclusivamente a su destinatario; si lo ha recibido por error, comuníquenoslo y elimínelo.</td></tr></table>",
        name = escape(name),
        email = escape(email),
        phone_link = PHONE.replace(' ', ""),
        wa_link = WHATSAPP.replace([' ', '+'], ""),
    );
    let mut plain = format!("-- \n{name}\n");
    if !role.is_empty() {
        plain.push_str(&format!("{role}\n"));
    }
    plain.push_str(&format!("CO-FI · Tel. {PHONE} · WhatsApp {WHATSAPP}\n{email} · {WEB}\n{ADDRESS}\nPolítica de privacidad: {PRIVACY_URL}"));
    Signature { html, plain, inline }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_company_signature_carries_each_accounts_own_name_role_and_address() {
        let account = Account { name: "Carmen Ramos <Galindo>".into(), role: "Administrativa".into(), email: "carmen@example.com".into(), ..Account::default() };
        let signature = cofi(&account);
        assert!(signature.html.contains("Carmen Ramos &lt;Galindo&gt;"), "the name is escaped");
        assert!(signature.html.contains("Administrativa") && signature.html.contains("mailto:carmen@example.com"));
        assert!(signature.plain.contains("Carmen Ramos") && signature.plain.contains("carmen@example.com"));
        // Cada imagen que el HTML cita va incrustada, y es un PNG.
        for image in &signature.inline {
            assert!(signature.html.contains(&format!("cid:{}", image.cid)));
            assert!(image.data.starts_with(b"\x89PNG"));
        }
        assert_eq!(signature.inline.len(), 2, "logo and QR");
        assert!(!cofi(&Account::default()).html.contains("font-size:12px;color:#1483b8\"></div>"), "no empty role line");
    }

    #[test]
    fn a_qr_code_grows_with_its_content() {
        let small = image::load_from_memory(&qr_png("https://www.co-fi.es").expect("encodes")).expect("is an image");
        let large = image::load_from_memory(&qr_png(&"x".repeat(300)).expect("encodes")).expect("is an image");
        assert_eq!(small.width(), small.height());
        assert!(large.width() > small.width());
    }
}
