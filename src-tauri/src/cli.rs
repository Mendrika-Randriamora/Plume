use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicI32, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

/// Manifeste publié avec la dernière release GitHub.
const UPDATE_ENDPOINT: &str =
    "https://github.com/Mendrika-Randriamora/Plume/releases/latest/download/latest.json";

/// Point d'entrée de la ligne de commande. Retourne `true` quand une commande a
/// été traitée et que l'interface graphique ne doit pas démarrer.
pub fn run() -> bool {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(command) = args.first() else {
        return false;
    };

    match command.as_str() {
        "help" | "--help" | "-h" => {
            print_help();
            true
        }
        "version" | "--version" | "-V" => {
            print_version();
            true
        }
        "check-update" | "check_update" => std::process::exit(check_update()),
        "update" => run_update(),
        "doc" | "docs" => serve_docs(),
        other => {
            eprintln!("Commande inconnue : {other}\n");
            print_help();
            std::process::exit(2);
        }
    }
}

fn print_version() {
    println!("Plume {}", env!("CARGO_PKG_VERSION"));
}

fn print_help() {
    println!(
        "\
Plume — garder votre machine légère

Usage :
  plume                Lance l'application
  plume help           Affiche cette aide
  plume version        Affiche la version installée
  plume check-update   Vérifie si une nouvelle version est disponible
  plume update         Télécharge et installe la mise à jour
  plume doc            Ouvre la documentation dans le navigateur

Options :
  -h, --help           Équivalent de « plume help »
  -V, --version        Équivalent de « plume version »"
    );
}

// ---------------------------------------------------------------------------
// Vérification des mises à jour
// ---------------------------------------------------------------------------

/// Compare la version publiée à la version installée. Ne construit aucune
/// fenêtre : la commande fonctionne donc sans serveur graphique.
fn check_update() -> i32 {
    // reqwest utilise rustls sans fournisseur par défaut : on installe ring.
    let _ = rustls::crypto::ring::default_provider().install_default();

    let current = match semver::Version::parse(env!("CARGO_PKG_VERSION")) {
        Ok(version) => version,
        Err(error) => {
            eprintln!("Version installée illisible : {error}");
            return 1;
        }
    };

    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            eprintln!("Impossible de préparer la vérification : {error}");
            return 1;
        }
    };

    let manifest = match client
        .get(UPDATE_ENDPOINT)
        .send()
        .and_then(|response| response.error_for_status())
    {
        Ok(response) => match response.json::<serde_json::Value>() {
            Ok(json) => json,
            Err(error) => {
                eprintln!("Réponse de mise à jour illisible : {error}");
                return 1;
            }
        },
        Err(error) => {
            eprintln!("Impossible de vérifier les mises à jour : {error}");
            return 1;
        }
    };

    let remote_raw = manifest
        .get("version")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let remote = match semver::Version::parse(remote_raw.trim_start_matches('v')) {
        Ok(version) => version,
        Err(error) => {
            eprintln!("Version publiée illisible : {error}");
            return 1;
        }
    };

    if remote > current {
        println!(
            "Nouvelle version disponible : {remote} (installée : {current}).\n\
             Lancez « plume update » pour l'installer."
        );
    } else {
        println!("Plume est à jour (version {current}).");
    }

    0
}

// ---------------------------------------------------------------------------
// Installation de la mise à jour
// ---------------------------------------------------------------------------

/// Lance le plugin de mise à jour dans une application Tauri sans fenêtre.
fn run_update() -> ! {
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();

    let exit_code = Arc::new(AtomicI32::new(1));
    let shared_code = exit_code.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            let code = exit_code.clone();
            tauri::async_runtime::spawn(async move {
                let status = match install_update(&handle).await {
                    Ok(true) => {
                        println!(
                            "Mise à jour installée. Relancez Plume pour utiliser la nouvelle version."
                        );
                        0
                    }
                    Ok(false) => {
                        println!(
                            "Plume est déjà à jour (version {}).",
                            env!("CARGO_PKG_VERSION")
                        );
                        0
                    }
                    Err(error) => {
                        eprintln!("Échec de la mise à jour : {error}");
                        1
                    }
                };
                code.store(status, Ordering::Relaxed);
                handle.exit(status);
            });
            Ok(())
        })
        .build(context);

    match app {
        Ok(app) => {
            app.run(|_, _| {});
            std::process::exit(shared_code.load(Ordering::Relaxed));
        }
        Err(error) => {
            eprintln!("Impossible de démarrer la mise à jour : {error}");
            std::process::exit(1);
        }
    }
}

async fn install_update(app: &tauri::AppHandle) -> Result<bool, String> {
    use tauri_plugin_updater::UpdaterExt;

    let updater = app.updater().map_err(|error| error.to_string())?;
    let update = updater.check().await.map_err(|error| error.to_string())?;

    let Some(update) = update else {
        return Ok(false);
    };

    println!(
        "Mise à jour {} disponible (installée : {}). Téléchargement…",
        update.version,
        env!("CARGO_PKG_VERSION")
    );

    update
        .download_and_install(|_chunk, _total| {}, || {})
        .await
        .map_err(|error| error.to_string())?;

    Ok(true)
}

// ---------------------------------------------------------------------------
// Documentation locale
// ---------------------------------------------------------------------------

/// Sert la documentation et ouvre la page d'accueil dans le navigateur.
fn serve_docs() -> ! {
    let root = match docs_dir() {
        Some(path) => match path.canonicalize() {
            Ok(path) => path,
            Err(error) => {
                eprintln!("Impossible de lire la documentation : {error}");
                std::process::exit(1);
            }
        },
        None => {
            eprintln!(
                "Documentation introuvable. Construisez-la avec « npm run docs:build », \
                 puis relancez « plume doc »."
            );
            std::process::exit(1);
        }
    };

    let listener = match TcpListener::bind("127.0.0.1:0") {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("Impossible de démarrer le serveur de documentation : {error}");
            std::process::exit(1);
        }
    };

    let address = match listener.local_addr() {
        Ok(address) => address,
        Err(error) => {
            eprintln!("Adresse du serveur illisible : {error}");
            std::process::exit(1);
        }
    };

    let url = format!("http://{address}/");
    println!("Documentation disponible sur {url}");
    println!("Appuyez sur Ctrl+C pour arrêter le serveur.");

    open_browser(&url);

    let root = Arc::new(root);
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            continue;
        };
        let root = root.clone();
        thread::spawn(move || {
            if let Err(error) = handle_request(stream, &root) {
                eprintln!("Requête de documentation ignorée : {error}");
            }
        });
    }

    std::process::exit(0);
}

/// Cherche le dossier qui contient la documentation construite.
fn docs_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(custom) = env::var("PLUME_DOCS_DIR") {
        candidates.push(PathBuf::from(custom));
    }

    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("docs"));
            candidates.push(dir.join("../Resources/docs"));
            candidates.push(dir.join("../lib/plume/docs"));
            candidates.push(dir.join("../lib/Plume/docs"));
            candidates.push(dir.join("../share/plume/docs"));
            // Développement : src-tauri/target/debug/plume → docs/dist.
            candidates.push(dir.join("../../../docs/dist"));
        }
    }

    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs/dist"));

    if let Ok(current) = env::current_dir() {
        candidates.push(current.join("docs/dist"));
    }

    candidates
        .into_iter()
        .find(|candidate| candidate.join("index.html").is_file())
}

fn handle_request(mut stream: std::net::TcpStream, root: &Path) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));

    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }

    // Consomme les en-têtes : le serveur ne lit aucun corps de requête.
    let mut header = String::new();
    loop {
        header.clear();
        if reader.read_line(&mut header)? == 0 {
            break;
        }
        if header == "\r\n" || header == "\n" {
            break;
        }
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or("/");

    if method != "GET" && method != "HEAD" {
        return write_response(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            b"Methode non autorisee.",
            method == "HEAD",
        );
    }

    let path = target.split(['?', '#']).next().unwrap_or("/");

    match resolve_file(root, path) {
        Some((file, bytes)) => {
            let mime = mime_type(&file);
            write_response(&mut stream, "200 OK", mime, &bytes, method == "HEAD")
        }
        None => write_response(
            &mut stream,
            "404 Not Found",
            "text/html; charset=utf-8",
            b"<!doctype html><html lang=\"fr\"><meta charset=\"utf-8\"><title>Page introuvable</title><body><h1>Page introuvable</h1><p>Cette page n'existe pas dans la documentation Plume.</p></body></html>",
            method == "HEAD",
        ),
    }
}

fn resolve_file(root: &Path, url_path: &str) -> Option<(PathBuf, Vec<u8>)> {
    let decoded = decode_url_path(url_path)?;
    if decoded.contains('\0') {
        return None;
    }

    let mut relative = Vec::new();
    for part in decoded.trim_start_matches('/').split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        relative.push(part);
    }

    let mut candidate = root.to_path_buf();
    for part in &relative {
        candidate.push(part);
    }

    let mut attempts = Vec::new();
    if relative.is_empty() || decoded.ends_with('/') {
        attempts.push(candidate.join("index.html"));
    } else {
        attempts.push(candidate.clone());
        attempts.push(candidate.join("index.html"));
    }

    for attempt in attempts {
        let Ok(canonical) = attempt.canonicalize() else {
            continue;
        };
        if !canonical.starts_with(root) || !canonical.is_file() {
            continue;
        }
        if let Ok(bytes) = fs::read(&canonical) {
            return Some((canonical, bytes));
        }
    }

    None
}

fn decode_url_path(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            let high = hex_value(bytes[index + 1])?;
            let low = hex_value(bytes[index + 2])?;
            output.push(high * 16 + low);
            index += 3;
        } else {
            output.push(bytes[index]);
            index += 1;
        }
    }

    String::from_utf8(output).ok()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn write_response(
    stream: &mut std::net::TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    head_only: bool,
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\
         \r\n",
        body.len()
    )?;

    if !head_only {
        stream.write_all(body)?;
    }
    stream.flush()
}

fn open_browser(url: &str) {
    #[cfg(target_os = "linux")]
    {
        if Command::new("xdg-open").arg(url).spawn().is_ok() {
            return;
        }
        let _ = Command::new("gio").args(["open", url]).spawn();
    }

    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }

    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
}
