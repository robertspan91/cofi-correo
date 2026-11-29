# COFI Correo

Cliente de correo IMAP/SMTP para Windows, parte de la suite ofimática de COFI (junto a COFI Textos y COFI Hojas).

- Cinta de pestañas, carpetas, lista de mensajes y panel de lectura.
- Leer, redactar, responder, responder a todos, reenviar, adjuntos, eliminar y marcar como no leído.
- Varias cuentas a la vez, cada una con sus carpetas; al redactar se elige desde cuál se envía.
- Interfaz en español e inglés (Vista > Idioma).
- La contraseña se guarda en el Administrador de credenciales de Windows, nunca en el archivo de configuración.

## Compilar

    cargo build --release

El instalador de Windows lo genera GitHub Actions (`.github/workflows/windows.yml`) en cada subida a `main`.

## Utilidades

    cofi-correo --demo                                   # datos ficticios, sin conexión
    cofi-correo --check HOST PUERTO USUARIO CONTRASEÑA   # prueba la conexión IMAP y lista carpetas y mensajes
