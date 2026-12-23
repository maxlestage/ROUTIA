//! Chaque page à travers le client de test de Paquets (sans port).

#[tokio::test]
async fn pages_render() {
    let client = routia_site::server::app().test().await;

    let res = client.get("/").await;
    assert_eq!(res.status(), 200);
    let html = res.text();
    assert!(html.contains(r#"<html lang="fr""#));
    assert!(html.contains("Une habitude"));
    assert!(html.contains(r#"data-island="hero""#));
    assert!(html.contains(r#"data-island="tower""#));
    assert!(html.contains(r#"popover"#));
    assert!(html.contains("rel=\"canonical\""));

    let res = client.get("/app/").await;
    assert_eq!(res.status(), 200);
    let html = res.text();
    assert!(html.contains(r#"data-island="tracker""#));
    assert!(html.contains("Nouvelle habitude"));

    let res = client.get("/mentions-legales/").await;
    assert_eq!(res.status(), 200);
    let html = res.text();
    assert!(html.contains("88 Colin P. Kelly Jr. Street"));
    for id in ["confidentialite", "licence"] {
        assert!(html.contains(&format!(r#"id="{id}""#)), "{id}");
    }

    let res = client.get("/introuvable").await;
    assert_eq!(res.status(), 404);
    assert!(res.text().contains("noindex"));

    let res = client.get("/sitemap.xml").await;
    let sitemap = res.text();
    assert!(sitemap.contains("/app/</loc>"));
    assert!(sitemap.contains("/mentions-legales/</loc>"));
    assert!(client.get("/robots.txt").await.text().contains("Sitemap:"));
    assert_eq!(client.get("/site.css").await.status(), 200);
}

#[tokio::test]
async fn every_page_has_the_whole_footer() {
    let client = routia_site::server::app().test().await;
    let home = client.get("/").await.text();
    for path in [
        "/",
        "/app/",
        "/mentions-legales/",
        "/offline.html",
        "/nulle-part",
    ] {
        let html = client.get(path).await.text();
        let footer = &html[html.find("<footer").expect("un pied de page")..];
        for text in [
            "© 2026 Maxime Nathan Lestage. Tous droits réservés.",
            "Routia est un projet indépendant, sans lien avec Apple ou Google.",
            "Les noms et marques cités appartiennent à leurs propriétaires.",
            "<strong>Conçu et développé par Maxime Nathan Lestage</strong>",
            r##"href="#top" aria-label="Retour en haut de la page""##,
            "<summary><span>Installer l&#x27;application</span>",
            r#"href="/mentions-legales/#licence""#,
            r#"href="https://github.com/maxlestage/ROUTIA/issues""#,
            r#"href="https://maxlestage.github.io/Rythme/""#,
        ] {
            assert!(footer.contains(text), "{path} : {text}");
        }
        // Chaque section citée dans le pied de page existe sur l'accueil.
        for anchor in footer.split("href=\"/#").skip(1) {
            let id = anchor.split('"').next().unwrap_or("");
            assert!(home.contains(&format!(r#"id="{id}""#)), "{path} : #{id}");
        }
        // `#top` mène en haut de la page seulement si aucun élément ne porte ce nom.
        assert!(!html.contains(r#"id="top""#), "{path}");
    }
}

#[tokio::test]
async fn the_installable_app() {
    let client = routia_site::server::app().test().await;
    let html = client.get("/").await.text();
    assert!(html.contains(r#"<link rel="manifest" href="/manifest.webmanifest"/>"#));
    assert!(html.contains("viewport-fit=cover"));
    assert!(html.contains(r#"navigator.serviceWorker.register("/sw.js")"#));

    let manifest = client.get("/manifest.webmanifest").await;
    assert_eq!(
        manifest.header("content-type"),
        Some("application/manifest+json")
    );
    let manifest: serde_json::Value = serde_json::from_str(&manifest.text()).expect("du JSON");
    for (key, value) in [("id", "/app/"), ("scope", "/"), ("lang", "fr")] {
        assert_eq!(manifest[key], value, "{key}");
    }
    // Chaque image du manifeste existe.
    let mut pictures = 0;
    for list in ["icons", "screenshots"] {
        for picture in manifest[list].as_array().expect(list) {
            let src = picture["src"].as_str().expect("src");
            assert_eq!(client.get(src).await.status(), 200, "{src}");
            pictures += 1;
        }
    }
    assert_eq!(pictures, 5);

    // Le worker garde les quatre pages et la feuille de style qu'elles demandent.
    let worker = client.get("/sw.js").await.text();
    assert!(worker.contains(r#"const PREFIX = "routia-";"#));
    assert!(worker.contains(
        r#"const PRECACHE = ["/","/app/","/mentions-legales/","/offline.html","/site.css?v="#
    ));
    let offline = client.get("/offline.html").await;
    assert_eq!(offline.status(), 200);
    assert!(offline.text().contains("Hors ligne, pas hors série."));
}
