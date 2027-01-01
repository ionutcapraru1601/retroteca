//! Paginile cu adresă proprie: câte una de joc și cea a aplicației.
//! Interfața este aceeași; aici se adaugă titlul, imaginea și textul pe care le citesc Google și Facebook.

use crate::{catalog::Item, web::S, Site};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use serde_json::{json, Value};

const LANGS: [&str; 6] = ["ro", "en", "de", "fr", "es", "zh"];

/// (titlul, descrierea) pentru prima pagină, în ordinea din LANGS.
const HOME: [(&str, &str); 6] = [
    ("Retroteca: jocurile copilăriei, cu un singur clic", "Jocuri de ZX Spectrum și Commodore 64 care pornesc direct în browser, raftul tău de titluri, recorduri, provocarea săptămânii și BBS Retrolab."),
    ("Retroteca: the games you grew up with, one click away", "ZX Spectrum and Commodore 64 games that start right in the browser, your own shelf, high scores, a weekly challenge and BBS Retrolab."),
    ("Retroteca: die Spiele von damals, mit einem Klick", "Spiele für ZX Spectrum und Commodore 64 direkt im Browser, dein eigenes Regal, Bestenlisten, die Wochenaufgabe und BBS Retrolab."),
    ("Retroteca : les jeux d’autrefois, en un clic", "Des jeux ZX Spectrum et Commodore 64 directement dans le navigateur, ton étagère, des records, le défi de la semaine et BBS Retrolab."),
    ("Retroteca: los juegos de entonces, con un clic", "Juegos de ZX Spectrum y Commodore 64 en el navegador, tu propia estantería, récords, el reto de la semana y BBS Retrolab."),
    ("Retroteca：一键重温老游戏", "直接在浏览器里玩 ZX Spectrum 和 Commodore 64 游戏，拥有自己的书架、纪录榜、每周挑战和 BBS Retrolab。"),
];

const APP: [(&str, &str); 6] = [
    ("Retroteca pentru Windows și Linux", "Aplicația care pornește jocuri și programe vechi cu un singur clic: MS-DOS, Windows 3.1 până la XP, ZX Spectrum, Commodore 64. Fără setări și fără emulatoare de instalat."),
    ("Retroteca for Windows and Linux", "The app that starts old games and programs with one click: MS-DOS, Windows 3.1 to XP, ZX Spectrum, Commodore 64. No settings and no emulators to install."),
    ("Retroteca für Windows und Linux", "Die App, die alte Spiele und Programme mit einem Klick startet: MS-DOS, Windows 3.1 bis XP, ZX Spectrum, Commodore 64. Ohne Einstellungen und ohne Emulatoren."),
    ("Retroteca pour Windows et Linux", "L’application qui lance les vieux jeux et programmes en un clic : MS-DOS, Windows 3.1 à XP, ZX Spectrum, Commodore 64. Sans réglages ni émulateurs à installer."),
    ("Retroteca para Windows y Linux", "La aplicación que abre juegos y programas antiguos con un clic: MS-DOS, Windows 3.1 a XP, ZX Spectrum, Commodore 64. Sin ajustes ni emuladores que instalar."),
    ("Retroteca，适用于 Windows 和 Linux", "一键启动老游戏和老软件：MS-DOS、Windows 3.1 到 XP、ZX Spectrum、Commodore 64。无需设置，也无需安装模拟器。"),
];

/// „Joacă în browser”, după numele jocului.
const PLAY: [&str; 6] = ["joacă în browser", "play in your browser", "im Browser spielen", "jouer dans le navigateur", "juega en el navegador", "在浏览器中畅玩"];

pub fn machine(m: &str) -> &str {
    match m {
        "zx48" => "ZX Spectrum 48K",
        "zx128" => "ZX Spectrum 128K",
        "c64" => "Commodore 64",
        "x16" => "Commander X16",
        m => m,
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Un cookie pus de pagină, citit ca text.
fn cookie<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get_all(header::COOKIE).iter().filter_map(|c| c.to_str().ok()).flat_map(|c| c.split(';')).find_map(|c| c.trim().strip_prefix(name)?.strip_prefix('='))
}

/// Tema aleasă, ca pagina să vină de la început în culorile ei. Prima este cea de la prima vizită.
const THEMES: [&str; 8] = ["dark", "light", "beige", "ember", "green", "dos", "commodore", "spectrum"];
fn theme(h: &HeaderMap) -> &'static str {
    let c = cookie(h, "tema");
    THEMES.iter().find(|t| Some(**t) == c).unwrap_or(&THEMES[0])
}

/// Ce va cere pagina imediat ce pornește: browserul le aduce odată cu programul, nu după el.
fn early(theme: &str, l: usize, data: &[String]) -> String {
    let fonts: &[&str] = match (THEMES.iter().position(|t| *t == theme) < Some(3), l) {
        (true, 0) => &["pixel.ttf", "inter-latin-400-normal.woff2", "inter-latin-600-normal.woff2", "inter-latin-700-normal.woff2", "inter-latin-ext-400-normal.woff2", "inter-latin-ext-600-normal.woff2"],
        (true, _) => &["pixel.ttf", "inter-latin-400-normal.woff2", "inter-latin-600-normal.woff2", "inter-latin-700-normal.woff2"],
        _ => &["jetbrains-mono-latin-400-normal.woff2", "jetbrains-mono-latin-700-normal.woff2"],
    };
    let mut out: String = fonts.iter().map(|f| format!("\n<link rel=\"preload\" as=\"font\" href=\"vendor/fonts/{f}\" crossorigin>")).collect();
    if l > 1 {
        out += &format!("\n<link rel=\"modulepreload\" href=\"lang/{}.js\">", LANGS[l]);
    }
    for u in data {
        out += &format!("\n<link rel=\"preload\" as=\"fetch\" href=\"{}\" crossorigin>", esc(u));
    }
    out
}

/// Limba paginii: cea din adresă, apoi cea aleasă din bara site-ului (cookie-ul `limba`), altfel româna.
fn lang(q: &Option<String>, h: &HeaderMap) -> usize {
    let find = |s: &str| LANGS.iter().position(|l| s == *l);
    q.as_deref()
        .and_then(find)
        .or_else(|| cookie(h, "limba").and_then(find))
        .unwrap_or(0)
}

/// Adresa unei pagini într-o limbă; româna este cea fără parametru.
fn at(path: &str, l: usize) -> String {
    if l == 0 { path.into() } else { format!("{path}?lang={}", LANGS[l]) }
}
fn all(path: &str) -> Vec<(&'static str, String)> {
    (0..LANGS.len()).map(|l| (LANGS[l], at(path, l))).collect()
}

/// Adresa publică a site-ului, fără bara de la sfârșit.
fn root(s: &Site, h: &HeaderMap) -> String {
    s.url.clone().unwrap_or_else(|| {
        let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).filter(|v| v.bytes().all(|b| b.is_ascii_alphanumeric() || b".:-[]".contains(&b))).unwrap_or("localhost");
        format!("{}://{host}", if s.https { "https" } else { "http" })
    })
}

struct Meta {
    lang: usize,
    path: String,
    title: String,
    about: String,
    image: String,
    /// Alte adrese ale aceleiași pagini, pe limbi.
    others: Vec<(&'static str, String)>,
    body: String,
    data: Option<Value>,
    /// Cererile cu care pornește pagina.
    early: Vec<String>,
}

fn shell(s: &Site, h: &HeaderMap, code: StatusCode, m: Meta) -> Response {
    let Ok(page) = std::fs::read_to_string(s.ui.join("index.html")) else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    let (root, title, about) = (root(s, h), esc(&m.title), esc(&m.about));
    let url = format!("{root}{}", m.path);
    let mut head = format!(
        "<base href=\"/\">\n<title>{title}</title>\n<meta name=\"description\" content=\"{about}\">\n<link rel=\"canonical\" href=\"{url}\">\n\
         <meta property=\"og:type\" content=\"website\">\n<meta property=\"og:site_name\" content=\"Retroteca\">\n<meta property=\"og:title\" content=\"{title}\">\n\
         <meta property=\"og:description\" content=\"{about}\">\n<meta property=\"og:url\" content=\"{url}\">\n<meta property=\"og:image\" content=\"{root}{}\">\n\
         <meta property=\"og:image:width\" content=\"1200\">\n<meta property=\"og:image:height\" content=\"630\">\n<meta name=\"twitter:card\" content=\"summary_large_image\">",
        m.image
    );
    for (l, p) in &m.others {
        head += &format!("\n<link rel=\"alternate\" hreflang=\"{l}\" href=\"{root}{p}\">");
    }
    if let Some(d) = m.data {
        // „<” scris ca \u003c nu poate închide eticheta script.
        head += &format!("\n<script type=\"application/ld+json\">{}</script>", d.to_string().replace('<', "\\u003c"));
    }
    let theme = theme(h);
    head += &early(theme, m.lang, &m.early);
    let page = page
        .replacen("<title>Retroteca</title>", &head, 1)
        .replacen("data-theme=\"dark\"", &format!("data-theme=\"{theme}\""), 1)
        .replacen("<html lang=\"ro\"", &format!("<html lang=\"{}\"", if LANGS[m.lang] == "zh" { "zh-Hans" } else { LANGS[m.lang] }), 1)
        .replacen("tabindex=\"-1\"></main>", &format!("tabindex=\"-1\"><div class=\"page\">{}</div></main>", m.body), 1);
    (code, [(header::VARY, "Cookie")], Html(page)).into_response()
}

#[derive(Deserialize)]
pub struct Q {
    lang: Option<String>,
}

fn links(s: &Site, l: usize) -> String {
    let games: String = s.catalog.shown(LANGS[l]).map(|i| format!("<li><a href=\"/joc/{}\">{}</a> ({})</li>", i.id, esc(&i.name), machine(&i.machine))).collect();
    format!("<ul>{games}<li><a href=\"/aplicatia\">{}</a></li></ul>", esc(APP[l].0))
}

pub async fn home(State(s): S, Query(q): Query<Q>, h: HeaderMap) -> Response {
    let l = lang(&q.lang, &h);
    let (title, about) = HOME[l];
    let body = format!("<h1>{}</h1><p>{}</p>{}", esc(title), esc(about), links(&s, l));
    shell(&s, &h, StatusCode::OK, Meta { lang: l, path: at("/", l), title: title.into(), about: about.into(), image: "/art/share.jpg".into(), others: all("/"), body, data: None, early: vec!["api/me".into(), format!("api/catalog?lang={}", LANGS[l]), format!("api/challenge?lang={}", LANGS[l])] })
}

pub async fn app(State(s): S, Query(q): Query<Q>, h: HeaderMap) -> Response {
    let l = lang(&q.lang, &h);
    let (title, about) = APP[l];
    let data = json!({"@context": "https://schema.org", "@type": "SoftwareApplication", "name": "Retroteca", "operatingSystem": "Windows, Linux", "applicationCategory": "GameApplication",
        "description": about, "softwareVersion": s.catalog.release()["version"], "offers": {"@type": "Offer", "price": "0", "priceCurrency": "EUR"}, "author": {"@type": "Organization", "name": "programART Entertainment", "url": "https://programart.ro/"}});
    let body = format!("<h1>{}</h1><p>{}</p>", esc(title), esc(about));
    shell(&s, &h, StatusCode::OK, Meta { lang: l, path: at("/aplicatia", l), title: title.into(), about: about.into(), image: "/art/share.jpg".into(), others: all("/aplicatia"), body, data: Some(data), early: vec!["api/me".into(), "api/release".into()] })
}

/// Același joc în cealaltă limbă.
pub fn twin<'a>(s: &'a Site, i: &Item) -> Option<&'a Item> {
    i.lang.as_ref()?;
    s.catalog.items.iter().find(|x| x.id != i.id && x.board() == i.board() && x.lang != i.lang)
}

pub async fn game(State(s): S, Path(id): Path<String>, Query(q): Query<Q>, h: HeaderMap) -> Response {
    let asked = lang(&q.lang, &h);
    let Some(i) = s.catalog.get(&id) else {
        let (title, about) = HOME[asked];
        return shell(&s, &h, StatusCode::NOT_FOUND, Meta { lang: asked, path: "/".into(), title: title.into(), about: about.into(), image: "/art/share.jpg".into(), others: vec![], body: links(&s, asked), data: None, early: vec![] });
    };
    // Un joc în română are pagina în română, oricine ar deschide-o.
    let l = if i.about.contains_key(LANGS[asked]) { asked } else { LANGS.iter().position(|x| i.about.contains_key(*x)).unwrap_or(1) };
    let (m, about) = (machine(&i.machine), i.about(LANGS[l]));
    let title = format!("{}, {m}: {}", i.name, PLAY[l]);
    let image = format!("/share/{}", i.id);
    let root = root(&s, &h);
    let others = twin(&s, i).map_or(vec![], |t| {
        let of = |x: &Item| if x.lang.as_deref() == Some("ro") { "ro" } else { "en" };
        vec![(of(i), format!("/joc/{}", i.id)), (of(t), format!("/joc/{}", t.id))]
    });
    let data = json!({"@context": "https://schema.org", "@type": "VideoGame", "name": i.name, "description": about, "url": format!("{root}/joc/{}", i.id), "image": format!("{root}{image}"),
        "gamePlatform": m, "applicationCategory": "Game", "operatingSystem": m, "datePublished": i.fact("date").map(String::from).or(i.year.map(|y| y.to_string())), "genre": i.fact("genre"), "inLanguage": i.fact("speaks"),
        "author": {"@type": "Person", "name": i.author}, "publisher": i.fact("publisher").map(|p| json!({"@type": "Organization", "name": p})), "offers": {"@type": "Offer", "price": "0", "priceCurrency": "EUR"}});
    let year = i.year.map(|y| format!(", {y}")).unwrap_or_default();
    let story: String = i.story(LANGS[l]).lines().map(|p| format!("<p>{}</p>", esc(p))).collect();
    let body = format!("<h1>{}</h1><p>{m}{year}. {}</p>{story}<p><img src=\"/cover/{}\" alt=\"{}\" width=\"240\" height=\"320\"></p>", esc(&i.name), esc(&i.author), i.id, esc(&i.name));
    shell(&s, &h, StatusCode::OK, Meta { lang: l, path: format!("/joc/{}", i.id), title, about: about.into(), image, others, body, data: Some(data), early: vec!["api/me".into(), format!("api/game/{}?lang={}", i.id, LANGS[asked])] })
}

pub async fn robots(State(s): S, h: HeaderMap) -> Response {
    let t = format!("User-agent: *\nDisallow: /api/\nDisallow: /media/\nDisallow: /file/\nDisallow: /bbs\n\nSitemap: {}/sitemap.xml\n", root(&s, &h));
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], t).into_response()
}

pub async fn sitemap(State(s): S, h: HeaderMap) -> Response {
    let root = root(&s, &h);
    let urls: String = ["/".to_string(), "/aplicatia".into()].into_iter().chain(s.catalog.items.iter().map(|i| format!("/joc/{}", i.id))).map(|p| format!("<url><loc>{root}{p}</loc></url>\n")).collect();
    let t = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{urls}</urlset>\n");
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], t).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_arrives_in_its_theme() {
        let with = |v: &str| HeaderMap::from_iter([(header::COOKIE, v.parse().unwrap())]);
        assert_eq!((theme(&HeaderMap::new()), theme(&with("sid=x; tema=ember")), theme(&with("tema=\"><b>"))), ("dark", "ember", "dark"));
        assert!(early("light", 0, &[]).contains("inter-latin-ext-400") && !early("dos", 0, &[]).contains("inter"));
        assert!(early("dark", 2, &["api/catalog?lang=de".into()]).contains("lang/de.js"));
        // Fișierele interfeței se cer toate odată: unul uitat ar aștepta să fie citite celelalte.
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui");
        let page = std::fs::read_to_string(ui.join("index.html")).unwrap();
        for f in std::fs::read_dir(&ui).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|f| f.ends_with(".js") && !["bbs.js", "x16.js"].contains(&f.as_str())) {
            assert!(page.contains(&format!("modulepreload\" href=\"{f}\"")), "{f} lipsește din index.html");
        }
        assert!(page.contains("<title>Retroteca</title>") && page.contains("data-theme=\"dark\"") && page.contains("tabindex=\"-1\"></main>"));
    }

    #[test]
    fn romanian_unless_chosen() {
        let with = |name: header::HeaderName, v: &str| HeaderMap::from_iter([(name, v.parse().unwrap())]);
        assert_eq!(lang(&None, &HeaderMap::new()), 0);
        assert_eq!(lang(&None, &with(header::ACCEPT_LANGUAGE, "en-US,en;q=0.9")), 0);
        assert_eq!(LANGS[lang(&None, &with(header::COOKIE, "sid=x; limba=de"))], "de");
        assert_eq!(LANGS[lang(&Some("fr".into()), &with(header::COOKIE, "limba=de"))], "fr");
        assert_eq!(lang(&Some("xx".into()), &with(header::COOKIE, "limba=<b>")), 0);
        assert_eq!((at("/", 0), at("/aplicatia", 1)), ("/".to_string(), "/aplicatia?lang=en".to_string()));
    }
}
