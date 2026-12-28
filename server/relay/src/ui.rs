//! Les composants des pages du relais, version 0.90 : les mêmes morceaux, avec les mêmes classes,
//! que les maquettes (`docs/refonte-0.90/cristal`, `portail.js` et `relay.js`), sans un seul style
//! en ligne. La mise en page est dans `assets/relais.css`.
//!
//! Règle d'échappement : [`h`], [`h_with`] et [`esc`] rendent du HTML sûr ; tout ce qui s'appelle
//! `html` dans une signature est déjà du HTML, tout ce qui s'appelle `text` ou `value` est échappé ici.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use crate::accounts::pages::{esc, title_text};
use crate::assets;
use crate::pages::Lang;
use crate::textes::{fill, text};

/// Le nom du relais, montré à côté du logo (`share.kybernow.app`) ; posé une fois, à son lancement.
static HOST: RwLock<String> = RwLock::new(String::new());

pub fn set_host(domain: &str) {
    *HOST.write().unwrap_or_else(|e| e.into_inner()) = domain.to_string();
}

pub fn host() -> String {
    HOST.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Le texte d'une clé, échappé.
pub fn h(lang: Lang, key: &str) -> String {
    esc(text(lang, key))
}

/// Le même, ses variables remplies ; le tout est échappé.
pub fn h_with(lang: Lang, key: &str, values: &[(&str, &str)]) -> String {
    esc(&fill(text(lang, key), values))
}

/// `*mot*` en gras, dans un texte déjà échappé.
pub fn strong(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + 16);
    for (i, part) in html.split('*').enumerate() {
        if i > 0 {
            out.push_str(if i % 2 == 1 { "<b>" } else { "</b>" });
        }
        out.push_str(part);
    }
    if html.matches('*').count() % 2 == 1 {
        out.push_str("</b>");
    }
    out
}

/// Un picto (24 × 24, trait de 1,6), tiré de `pictos.svg`.
pub fn pic(name: &str) -> String {
    static PATHS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    let paths = PATHS.get_or_init(|| {
        assets::PICTOS
            .split("<symbol id=\"")
            .skip(1)
            .filter_map(|s| {
                let (id, rest) = s.split_once('"')?;
                Some((id, rest.split_once(" d=\"")?.1.split_once('"')?.0))
            })
            .collect()
    });
    debug_assert!(paths.contains_key(name), "picto inconnu : {name}");
    format!("<svg class=\"pic\" viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"{}\"/></svg>", paths.get(name).copied().unwrap_or_default())
}

/// Le bloc (moitié plâtre, moitié cristal) ; éteint : sans lumière.
pub fn block(on: bool) -> &'static str {
    if on { "<i class=\"pb\" aria-hidden=\"true\"></i>" } else { "<i class=\"pb eteint\" aria-hidden=\"true\"></i>" }
}

/// L'état, toujours suivi d'un mot : `""` en ligne, `veille`, `eteint`, `alerte`.
pub fn dot(state: &str) -> String {
    format!("<i class=\"voyant {state}\" aria-hidden=\"true\"></i>")
}

/// L'initiale d'une personne.
pub fn initial(name: &str) -> String {
    let c = name.trim().chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "•".into());
    format!("<i class=\"w-ini\" aria-hidden=\"true\">{}</i>", esc(&c))
}

/// Le symbole, écrit en ligne : posé en image, le navigateur le calerait au pixel.
fn symbol() -> &'static str {
    static SYMBOL: OnceLock<String> = OnceLock::new();
    SYMBOL.get_or_init(|| {
        let svg = assets::SYMBOL;
        let paths = svg.find("<path").and_then(|a| svg.rfind("</svg>").map(|b| svg[a..b].trim())).unwrap_or_default();
        // Les facettes et la coupe, comme dans les maquettes ; pas le fond rentré du favicon (sans trait).
        let paths: String = paths.split_inclusive("/>").filter(|p| p.contains("stroke")).collect();
        format!("<svg class=\"sym\" viewBox=\"-1 -1 50 50\" aria-hidden=\"true\">{}</svg>", paths.replace("class=\"g\"", "class=\"s-gaine\""))
    })
}

/// Le symbole seul.
pub fn logo_symbol() -> String {
    symbol().to_string()
}

pub fn logo() -> String {
    format!("<span class=\"logo\" role=\"img\" aria-label=\"KyberNow Share\">{}<span aria-hidden=\"true\"><b>KyberNow</b><em>share</em></span></span>", symbol())
}

/// Un code en cases : une espace ou un tiret sépare les groupes.
pub fn tiles(code: &str) -> String {
    let cells: String =
        code.chars().map(|c| if c == ' ' || c == '-' { "<i class=\"esp\"></i>".to_string() } else { format!("<i aria-hidden=\"true\">{}</i>", esc(&c.to_string())) }).collect();
    format!("<span class=\"code\" role=\"img\" aria-label=\"{}\">{cells}</span>", esc(code))
}

/// Un lien en bouton ; `class` : `pr` (principal), `gr` (grand), `pt` (petit), `nu` (sans contour).
pub fn link(href: &str, class: &str, icon: &str, html: &str) -> String {
    let icon = if icon.is_empty() { String::new() } else { pic(icon) };
    format!("<a class=\"bt {class}\" href=\"{href}\">{icon}<span>{html}</span></a>")
}

/// Le bouton d'un formulaire ; `action` : la valeur du champ `action`, s'il y en a un.
pub fn submit(class: &str, icon: &str, html: &str, action: &str) -> String {
    let icon = if icon.is_empty() { String::new() } else { pic(icon) };
    let action = if action.is_empty() { String::new() } else { format!(" name=\"action\" value=\"{action}\"") };
    format!("<button class=\"bt {class}\" type=\"submit\"{action}>{icon}<span>{html}</span></button>")
}

/// Une erreur, sous son champ ou au-dessus du formulaire.
pub fn error(html: &str, id: &str) -> String {
    let id = if id.is_empty() { String::new() } else { format!(" id=\"{id}\"") };
    format!("<p class=\"p-err\"{id} role=\"alert\">{}<span>{html}</span></p>", pic("alerte"))
}

/// Après un refus, le curseur va dans le premier champ faux : un lecteur d'écran y lit le champ et son
/// erreur (`aria-describedby`). Un seul `autofocus` par page.
fn focus_error(html: &str) -> String {
    const WRONG: &str = " aria-invalid=\"true\"";
    if !html.contains(WRONG) {
        return html.to_string();
    }
    html.replace(" autofocus", "").replacen(WRONG, &format!("{WRONG} autofocus"), 1)
}

/// Un champ : le libellé, la saisie, l'erreur, l'aide.
#[derive(Debug, Clone, Copy)]
pub struct Field<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub label: &'a str,
    pub kind: &'a str,
    pub autocomplete: &'a str,
    /// Les autres attributs, tels quels (`maxlength="7" inputmode="numeric"`).
    pub attrs: &'a str,
    pub value: &'a str,
    pub placeholder: &'a str,
    pub error: Option<&'a str>,
    pub help: &'a str,
    /// Un champ court, pour un code.
    pub short: bool,
    pub focus: bool,
    pub optional: bool,
}

impl Default for Field<'_> {
    fn default() -> Self {
        Field { id: "", name: "", label: "", kind: "text", autocomplete: "off", attrs: "", value: "", placeholder: "", error: None, help: "", short: false, focus: false, optional: false }
    }
}

/// `label`, `error` et `help` sont du HTML ; `value` et `placeholder` sont échappés ici.
pub fn field(f: &Field<'_>) -> String {
    let (err_id, help_id) = (format!("{}-e", f.id), format!("{}-a", f.id));
    let mut described = Vec::new();
    if !f.help.is_empty() {
        described.push(help_id.as_str());
    }
    if f.error.is_some() {
        described.push(err_id.as_str());
    }
    let described = if described.is_empty() { String::new() } else { format!(" aria-describedby=\"{}\"", described.join(" ")) };
    format!(
        "<div class=\"champ w-champ{faux}{court}\"><label for=\"{id}\">{label}</label><input id=\"{id}\" name=\"{name}\" type=\"{kind}\" autocomplete=\"{auto}\"{attrs}{value}{placeholder}{described}{invalid}{required}{focus}>{error}{help}</div>",
        faux = if f.error.is_some() { " faux" } else { "" },
        court = if f.short { " court" } else { "" },
        id = f.id,
        label = f.label,
        name = f.name,
        kind = f.kind,
        auto = f.autocomplete,
        attrs = if f.attrs.is_empty() { String::new() } else { format!(" {}", f.attrs) },
        value = if f.value.is_empty() { String::new() } else { format!(" value=\"{}\"", esc(f.value)) },
        placeholder = if f.placeholder.is_empty() { String::new() } else { format!(" placeholder=\"{}\"", esc(f.placeholder)) },
        invalid = if f.error.is_some() { " aria-invalid=\"true\"" } else { "" },
        required = if f.optional { "" } else { " required" },
        focus = if f.focus { " autofocus" } else { "" },
        error = f.error.map(|e| error(e, &err_id)).unwrap_or_default(),
        help = if f.help.is_empty() { String::new() } else { format!("<p class=\"w-aide\" id=\"{help_id}\">{}</p>", f.help) },
    )
}

/// Une case à cocher ; `html` : son texte.
pub fn check(name: &str, value: &str, html: &str, on: bool, required: bool, error_html: Option<&str>) -> String {
    format!(
        "<label class=\"w-coche{faux}\"><input type=\"checkbox\" name=\"{name}\" value=\"{value}\"{on}{required}{invalid}><i>{tick}</i><span>{html}</span></label>{err}",
        faux = if error_html.is_some() { " faux" } else { "" },
        on = if on { " checked" } else { "" },
        required = if required { " required" } else { "" },
        invalid = if error_html.is_some() { format!(" aria-invalid=\"true\" aria-describedby=\"{name}-e\"") } else { String::new() },
        tick = pic("ok"),
        err = error_html.map(|e| error(e, &format!("{name}-e"))).unwrap_or_default(),
    )
}

/// Un choix en carte ; `lead` : son picto ou son initiale (vide : une puce).
pub fn card(name: &str, value: &str, on: bool, lead: &str, title_html: &str, detail_html: &str) -> String {
    format!(
        "<label class=\"w-carte\"><input type=\"radio\" name=\"{name}\" value=\"{}\"{}>{}<span><b>{title_html}</b>{}</span></label>",
        esc(value),
        if on { " checked" } else { "" },
        if lead.is_empty() { "<i></i>" } else { lead },
        if detail_html.is_empty() { String::new() } else { format!("<small>{detail_html}</small>") },
    )
}

/// Une ligne de liste : ce qui la précède, le nom, le détail, ce qu'on y fait.
pub fn row(lead: &str, name_html: &str, detail_html: &str, acts: &str) -> String {
    let detail = if detail_html.is_empty() { String::new() } else { format!("<small>{detail_html}</small>") };
    format!("<li>{lead}<div><b>{name_html}</b>{detail}</div>{acts}</li>")
}

/// Une ligne de la fiche « quoi, d'où, pour qui ».
pub fn fact(class: &str, label_html: &str, value_html: &str) -> String {
    format!("<div class=\"{class}\"><dt>{label_html}</dt><dd>{value_html}</dd></div>")
}

/// Le document d'une page.
#[derive(Debug, Clone, Copy, Default)]
pub struct Doc<'a> {
    /// Texte ou HTML : échappé ici, quoi qu'on lui passe ([`title_text`]).
    pub title: &'a str,
    pub description: &'a str,
    /// Des balises de plus dans `<head>` (un rafraîchissement, un script).
    pub head: &'a str,
}

pub fn document(lang: Lang, doc: Doc<'_>, inner: &str) -> String {
    let inner = &focus_error(inner);
    let description = if doc.description.is_empty() { String::new() } else { format!("\n<meta name=\"description\" content=\"{}\">", esc(doc.description)) };
    format!(
        "<!doctype html>\n<html lang=\"{lang}\" data-tint=\"glacier\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\">\n<meta name=\"color-scheme\" content=\"light dark\">\n<meta name=\"theme-color\" content=\"#F2F5F6\" media=\"(prefers-color-scheme: light)\">\n<meta name=\"theme-color\" content=\"#05070A\" media=\"(prefers-color-scheme: dark)\">\n<meta name=\"robots\" content=\"noindex\">{description}\n<link rel=\"icon\" type=\"image/svg+xml\" href=\"{icon}\">\n<link rel=\"preload\" href=\"{font}\" as=\"font\" type=\"font/woff2\" crossorigin>\n<link rel=\"stylesheet\" href=\"{css}\">\n<title>{title}</title>{head}{scripts}\n</head>\n<body>\n{inner}\n</body>\n</html>\n",
        lang = lang.code(),
        icon = assets::url("share-glacier.svg"),
        font = assets::url("archivo.woff2"),
        // L'espace du compte et la gestion ont leur barre, ou le tour d'accueil ; les autres pages s'en passent.
        css = assets::url(if inner.contains("w-barre") || inner.contains("w-tour") { "espace.css" } else { "relais.css" }),
        title = title_text(doc.title),
        head = doc.head,
        scripts = crate::accounts::pages::page_scripts(inner),
    )
}

/// Le lien vers l'autre langue ; `here` : l'adresse de la page, sa requête comprise (échappée ici).
pub fn other_language(lang: Lang, here: &str) -> String {
    let (code, name) = match lang {
        Lang::Fr => ("en", "English"),
        Lang::En => ("fr", "Français"),
    };
    let (path, query) = here.split_once('?').unwrap_or((here, ""));
    let query = if query.is_empty() { String::new() } else { format!("&{query}") };
    format!("<a class=\"w-lang\" href=\"{}?lang={code}{}\" hreflang=\"{code}\" lang=\"{code}\">{name}</a>", esc(path), esc(&query))
}

/// La page d'un formulaire ou d'un message : le logo et le nom du relais, une colonne, le bloc à côté.
#[derive(Debug, Clone, Copy, Default)]
pub struct Gate<'a> {
    pub title_html: &'a str,
    /// Le texte sous le titre (HTML), ou rien.
    pub lead_html: &'a str,
    pub body: &'a str,
    /// Le bloc est allumé.
    pub on: bool,
    /// Où mène le logo.
    pub home: &'a str,
    /// L'adresse de la page, pour l'autre langue.
    pub here: &'a str,
    pub head: &'a str,
}

pub fn gate(lang: Lang, g: Gate<'_>) -> String {
    let host = host();
    let host = if host.is_empty() { String::new() } else { format!("<span class=\"mono d2\">{}</span>", esc(&host)) };
    let inner = format!(
        "<main class=\"w-porte\"><div class=\"w-corps\"><header class=\"w-ptete\"><a href=\"{home}\">{logo}</a>{host}{other}</header><div class=\"w-form\"><h1>{title}</h1>{lead}{body}</div></div><div class=\"w-vis\" aria-hidden=\"true\">{block}</div></main>",
        home = if g.home.is_empty() { "/" } else { g.home },
        logo = logo(),
        other = other_language(lang, g.here),
        title = g.title_html,
        lead = if g.lead_html.is_empty() { String::new() } else { format!("<p class=\"i-lead\">{}</p>", g.lead_html) },
        body = g.body,
        block = block(g.on),
    );
    document(lang, Doc { title: &format!("{} · KyberNow Share", g.title_html), description: "", head: g.head }, &inner)
}

/// Un texte à lire (confidentialité, conditions) : la barre, puis une colonne.
pub fn reading(lang: Lang, title_html: &str, here: &str, body: &str) -> String {
    let inner = format!(
        "<div class=\"a-barre\"><a class=\"a-marq\" href=\"/\">{logo}</a><span class=\"w-sort act\">{other}<a class=\"bt nu pt\" href=\"/\"><span>{back}</span></a></span></div><main class=\"w-corps w-lire\">{body}</main>",
        logo = logo(),
        other = other_language(lang, here),
        back = h(lang, "admin.common.back"),
    );
    document(lang, Doc { title: &format!("{title_html} · KyberNow Share"), ..Doc::default() }, &inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echappe_les_valeurs() {
        let evil = "<img src=x onerror=alert(1)>\"'";
        for html in [
            h_with(Lang::Fr, "relay.approve.tv.connectToYourAccount", &[("appareil", evil)]),
            field(&Field { id: "a", name: "a", value: evil, placeholder: evil, ..Field::default() }),
            tiles(evil),
            initial(evil),
            other_language(Lang::Fr, &format!("/compte?x={evil}")),
        ] {
            assert!(!html.contains("<img") && !html.contains("onerror=alert(1)>\"'"), "{html}");
        }
        assert_eq!(strong("*a* b *c*"), "<b>a</b> b <b>c</b>");
        assert_eq!(strong("*a"), "<b>a</b>", "toujours refermé");
    }

    #[test]
    fn pictos_et_document() {
        assert!(pic("passkey").contains("d=\"M8.5 11"));
        let page = document(Lang::Fr, Doc { title: "A <b>B</b>", ..Doc::default() }, "x");
        assert!(page.contains("<title>A B</title>") && page.contains("data-tint=\"glacier\"") && !page.contains("style="));
    }
}
