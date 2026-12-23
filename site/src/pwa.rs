//! L'application installable : le manifeste, les balises de chaque page, et le service
//! worker (`sw.js`), qui garde le site lisible sans réseau.
//!
//! Paquets sait écrire les deux (`App::pwa`), mais sans les captures, les raccourcis ni la
//! page hors ligne de ce site : il sert donc les siens.

use std::path::Path;

use serde_json::{Value, json};

use crate::server::version;

/// La page montrée, sans réseau, pour une adresse jamais ouverte.
pub const OFFLINE: &str = "/offline.html";

const COLOR: &str = "#0b0820";

/// Les balises d'une page installable, et le script qui lance le service worker (Paquets
/// ajoute son empreinte à la Content-Security-Policy). Ce `viewport` remplace celui que
/// Paquets écrit avant : la page peut passer sous l'encoche, et `site.css` garde le contenu
/// à l'intérieur avec `env(safe-area-inset-*)`.
pub fn head() -> String {
    format!(
        r##"<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"/><meta name="theme-color" content="{COLOR}"/><link rel="manifest" href="/manifest.webmanifest"/><link rel="apple-touch-icon" sizes="180x180" href="/assets/apple-touch-icon.png"/><meta name="mobile-web-app-capable" content="yes"/><meta name="apple-mobile-web-app-capable" content="yes"/><meta name="apple-mobile-web-app-status-bar-style" content="black"/><meta name="apple-mobile-web-app-title" content="Routia"/><script>{}</script>"##,
        paquets::active::pwa::register_script("/sw.js")
    )
}

/// `/manifest.webmanifest`. L'`id` est la page que l'icône ouvre : c'est le nom que les
/// navigateurs donnaient déjà à l'application, celles qui sont installées restent les mêmes.
pub fn manifest() -> Value {
    json!({
        "id": "/app/",
        "name": "Routia",
        "short_name": "Routia",
        "description": "Le tracker d'habitudes minimaliste : une habitude à la fois.",
        "lang": "fr",
        "dir": "ltr",
        "start_url": "/app/",
        "scope": "/",
        "display": "standalone",
        "theme_color": COLOR,
        "background_color": COLOR,
        "categories": ["health", "lifestyle", "productivity"],
        "icons": [
            { "src": "/assets/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any" },
            { "src": "/assets/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any" },
            { "src": "/assets/icon-maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" }
        ],
        "screenshots": [
            { "src": "/assets/capture-telephone.webp", "sizes": "780x1688", "type": "image/webp", "form_factor": "narrow", "label": "Une habitude suivie dans Routia, sur un téléphone" },
            { "src": "/assets/capture-ordinateur.webp", "sizes": "1280x800", "type": "image/webp", "form_factor": "wide", "label": "L'accueil de Routia sur un ordinateur" }
        ],
        "shortcuts": [
            { "name": "Mes habitudes", "short_name": "Habitudes", "url": "/app/", "icons": [{ "src": "/assets/icon-192.png", "sizes": "192x192", "type": "image/png" }] },
            { "name": "Questions fréquentes", "short_name": "FAQ", "url": "/#faq", "icons": [{ "src": "/assets/icon-192.png", "sizes": "192x192", "type": "image/png" }] }
        ]
    })
}

/// `/sw.js` : garde `pages` (leur adresse et leur HTML) et chaque fichier qu'elles demandent.
/// La version est une empreinte de tout cela, de `public/` et de `pkg/`.
pub fn worker(pages: &[(&str, String)]) -> String {
    let mut precache: Vec<&str> = pages.iter().map(|(url, _)| *url).collect();
    let mut content = Vec::new();
    for (_, html) in pages {
        content.extend_from_slice(html.as_bytes());
        for url in files_of(html) {
            // Une adresse donnée deux fois annulerait l'installation.
            if !precache.contains(&url) {
                precache.push(url);
            }
        }
    }
    for folder in ["public", "pkg"] {
        for file in crate::export::files(Path::new(folder)) {
            content.extend_from_slice(file.to_string_lossy().as_bytes());
            content.extend(std::fs::read(&file).unwrap_or_default());
        }
    }
    include_str!("sw.js")
        .replace("__VERSION__", &version(&content))
        .replace("__PRECACHE__", &json!(precache).to_string())
}

/// Les fichiers du site qu'une page demande : styles, scripts, WebAssembly, icônes, manifeste.
fn files_of(html: &str) -> impl Iterator<Item = &str> {
    html.split('"').filter(|url| {
        let path = url.split('?').next().unwrap_or(url);
        let extension = path.rsplit('.').next().unwrap_or("");
        url.starts_with('/')
            && !url.contains([' ', '<', '>'])
            && *url != "/sw.js"
            && ["css", "js", "wasm", "png", "svg", "webmanifest"].contains(&extension)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worker_keeps_the_pages_and_their_files() {
        let html = r#"<link href="/site.css?v=1"/><img src="/a.png"/><a href="/#faq">x</a><a href="/a.b/">y</a><script>import init from "/pkg/a.js";r("/sw.js")</script><img src="/a.png"/>"#;
        let js = worker(&[("/", html.into()), (OFFLINE, "<p>x</p>".into())]);
        assert!(
            js.contains(
                r#"const PRECACHE = ["/","/offline.html","/site.css?v=1","/a.png","/pkg/a.js"];"#
            ),
            "{js}"
        );
        assert!(js.contains(r#"const PREFIX = "routia-";"#));
        assert!(!js.contains("__"), "une marque reste dans le worker");
        // Un autre contenu, un autre cache.
        assert_ne!(js, worker(&[("/", "autre".into())]));
    }
}
