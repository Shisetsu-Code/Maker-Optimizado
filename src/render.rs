use crate::model::*;
use std::fmt::Write as _;

pub const SURFACE_CSS: &str = include_str!("../frontend/surface.css");

pub fn escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}
fn accent_ink(color: &str) -> &'static str {
    let channel = |start| {
        let n = u8::from_str_radix(&color[start..start + 2], 16).unwrap_or(0) as f64 / 255.;
        if n <= 0.04045 {
            n / 12.92
        } else {
            ((n + 0.055) / 1.055).powf(2.4)
        }
    };
    if 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5) > 0.179 {
        "#111111"
    } else {
        "#ffffff"
    }
}
fn layout(l: Layout) -> &'static str {
    match l {
        Layout::Rail => "rail",
        Layout::Top => "top",
        Layout::Compact => "compact",
        Layout::Editorial => "editorial",
        Layout::Rooms => "rooms",
        Layout::Immersive => "immersive",
    }
}
fn font(f: Font) -> &'static str {
    match f {
        Font::System => "system",
        Font::Condensed => "condensed",
        Font::Editorial => "editorial",
        Font::Barlow => "barlow",
        Font::Archivo => "archivo",
        Font::Oswald => "oswald",
    }
}
fn node_style(n: &Component) -> String {
    let mut css = String::new();
    if let Some(s) = &n.style.color {
        write!(css, "--node-ink:{s};").unwrap();
    }
    if let Some(s) = &n.style.background {
        write!(css, "--node-bg:{s};").unwrap();
    }
    if let Some(s) = n.style.radius {
        write!(css, "--node-radius:{s}px;").unwrap();
    }
    if let Some(s) = n.style.padding {
        write!(css, "--node-padding:{s}px;").unwrap();
    }
    if let Some(s) = n.style.font_size {
        write!(css, "--node-size:{s}px;").unwrap();
    }
    if let Some(s) = n.style.columns {
        write!(css, "--columns:{s};").unwrap();
    }
    if let Some(s) = n.style.font_weight {
        write!(css, "--node-weight:{s};").unwrap();
    }
    if let Some(s) = n.style.align {
        write!(css, "text-align:{};", s.css()).unwrap();
    }
    if let Some(s) = &n.style.border_color {
        write!(css, "border-color:{s};border-style:solid;").unwrap();
    }
    if let Some(s) = n.style.border_width {
        write!(css, "border-width:{s}px;border-style:solid;").unwrap();
    }
    if let Some(s) = n.style.width {
        write!(css, "width:{s}%;").unwrap();
    }
    if let Some(s) = n.style.height {
        write!(css, "min-height:{s}px;").unwrap();
    }
    if let Some(s) = n.style.fit {
        write!(css, "--node-fit:{};", s.css()).unwrap();
    }
    if let Some(s) = n.style.position {
        write!(css, "--node-position:{};", s.css()).unwrap();
    }
    css
}
fn artwork(n: &Component) -> String {
    if let Some(image) = &n.image {
        format!(
            "<img class=\"art-image\" alt=\"{}\" src=\"{}\" loading=\"lazy\" decoding=\"async\">",
            escape(&n.title),
            escape(image)
        )
    } else if let Some(asset) = &n.asset {
        format!(
            "<img class=\"art-image\" alt=\"{}\" src=\"/media/objects/{}\" loading=\"lazy\" decoding=\"async\">",
            escape(&n.title),
            escape(asset)
        )
    } else {
        let symbols = ["✦", "◆", "♠", "◈", "☀", "✧", "♛", "◉", "◇", "❖", "●", "✺"];
        format!(
            "<span class=\"art art-{}\" aria-hidden=\"true\"><span>{}</span></span>",
            n.art,
            symbols[usize::from(n.art)]
        )
    }
}
fn optional_artwork(n: &Component, class: &str) -> String {
    if n.image.is_some() || n.asset.is_some() {
        format!("<div class=\"{class}\">{}</div>", artwork(n))
    } else {
        String::new()
    }
}
fn button(n: &Component) -> String {
    if n.button.is_empty() {
        String::new()
    } else {
        format!(
            "<button type=\"button\" class=\"action\" data-demo=\"true\">{}</button>",
            escape(&n.button)
        )
    }
}
/// Cómo se arma el HTML: editor/exportación (estilos en línea) o sitio publicado (estilos en una hoja aparte,
/// para una CSP sin `unsafe-inline`, y marcas `data-site-*` para el runtime de la plataforma).
struct Ctx<'a> {
    preview: bool,
    site: Option<&'a mut String>,
}
impl Ctx<'_> {
    fn style_attr(&mut self, id: &str, css: &str) -> String {
        match &mut self.site {
            Some(sheet) => {
                if !css.is_empty() {
                    write!(sheet, "#{}{{{css}}}", escape(id)).unwrap();
                }
                String::new()
            }
            None => format!(" style=\"{css}\""),
        }
    }
}
fn site_button(n: &Component, ctx: &Ctx) -> String {
    if ctx.site.is_none() || n.button.is_empty() {
        return button(n);
    }
    if n.kind == Kind::Header {
        format!(
            "<button type=\"button\" class=\"action\" data-site-login>{}</button><span class=\"site-account\" data-site-account hidden></span><span class=\"site-currency\" data-site-currency></span>",
            escape(&n.button)
        )
    } else {
        format!(
            "<a class=\"action\" href=\"#catalog\">{}</a>",
            escape(&n.button)
        )
    }
}
fn render_node(out: &mut String, n: &Component, theme: &Theme, ctx: &mut Ctx) {
    let preview = ctx.preview;
    if n.hidden && !preview {
        return;
    }
    let hidden = if n.hidden {
        " data-hidden=\"true\""
    } else {
        ""
    };
    let style = ctx.style_attr(&n.id, &node_style(n));
    let attr = format!(
        "id=\"{}\" data-component=\"{}\"{}{}",
        escape(&n.id),
        escape(&n.id),
        style,
        hidden
    );
    let site = ctx.site.is_some();
    let title = escape(&n.title);
    let text = escape(&n.text);
    match n.kind {
        Kind::Header => {
            write!(out,"<header class=\"component header\" {attr}><a class=\"brand\" href=\"#surface\">{}{}</a><nav><a href=\"#catalog\">{title}</a><a href=\"#categories\">Categorías</a><a href=\"#live\">En vivo</a></nav><span class=\"header-caption\">{text}</span>{}</header>",if n.image.is_some() || n.asset.is_some() {optional_artwork(n,"brand-art")} else {"<span class=\"brand-mark\">M</span>".to_owned()},escape(&theme.brand),site_button(n, ctx)).unwrap();
        }
        Kind::Hero => {
            write!(out,"<section class=\"component hero\" {attr}><div class=\"hero-copy\"><span class=\"eyebrow\">EXPERIENCIA · DEMO</span><h1>{title}</h1><p>{text}</p>{}</div><div class=\"hero-art\">{}</div></section>",site_button(n, ctx),artwork(n)).unwrap();
        }
        Kind::Categories | Kind::Catalog | Kind::Live | Kind::Metrics | Kind::Activity => {
            let group = match n.kind {
                Kind::Categories => "categories",
                Kind::Catalog => "catalog",
                Kind::Live => "live",
                Kind::Metrics => "metrics",
                _ => "activity",
            };
            write!(out,"<section class=\"component group {group}\" {attr}><div class=\"section-head\"><div><h2>{title}</h2><p>{text}</p></div>{}</div>",if site && n.kind == Kind::Catalog { String::new() } else { site_button(n, ctx) }).unwrap();
            out.push_str(&optional_artwork(n, "section-art"));
            // En el sitio publicado, la grilla del catálogo la llena el runtime con los juegos reales del casino.
            if site && n.kind == Kind::Catalog {
                out.push_str("<div class=\"items\" data-site-games></div></section>");
                return;
            }
            if n.kind == Kind::Catalog {
                write!(out,"<label class=\"search-label\">Buscar <input type=\"search\" class=\"catalog-search\" placeholder=\"{}\" data-search=\"true\"></label>",escape(n.style.placeholder.as_deref().unwrap_or("Buscar juegos"))).unwrap();
            }
            out.push_str("<div class=\"items\">");
            for child in &n.children {
                render_node(out, child, theme, ctx);
            }
            out.push_str("</div></section>");
        }
        Kind::Tile => {
            write!(out,"<article class=\"component tile\" {attr}><div class=\"tile-art{}\">{}</div><div class=\"tile-copy\"><h3>{title}</h3><p>{text}</p>{}</div></article>",if n.image.is_some() || n.asset.is_some() {" has-artwork"} else {""},artwork(n),button(n)).unwrap();
        }
        Kind::Footer => {
            write!(out,"<footer class=\"component footer\" {attr}><strong>{title}</strong><p>{text}</p>{}{}</footer>",optional_artwork(n,"section-art"),button(n)).unwrap();
        }
        Kind::Text => {
            write!(out,"<section class=\"component text-block\" {attr}><h2>{title}</h2><p>{text}</p>{}{}</section>",optional_artwork(n,"section-art"),button(n)).unwrap();
        }
        Kind::Image => {
            write!(out,"<section class=\"component image-block\" {attr}><h2>{title}</h2><div class=\"image-content\">{}</div><p>{text}</p>{}</section>",artwork(n),button(n)).unwrap();
        }
    }
}

pub fn catalog_card(n: &Component, game: &str, favorite: bool, preview: bool) -> String {
    if n.hidden && !preview {
        return String::new();
    }
    let hidden = if n.hidden {
        " data-hidden=\"true\""
    } else {
        ""
    };
    let id = escape(&n.id);
    let game = escape(game);
    let pressed = if favorite { "true" } else { "false" };
    let mark = if favorite { "♥" } else { "♡" };
    let action = if n.button.is_empty() {
        "Ver demo".to_owned()
    } else {
        escape(&n.button)
    };
    format!(
        "<article class=\"component tile catalog-card\" id=\"{id}\" data-component=\"{id}\" data-catalog-card=\"{game}\" style=\"{}\"{hidden}><div class=\"tile-art\">{}</div><div class=\"tile-copy\"><h3>{}</h3><p>{}</p><button type=\"button\" class=\"action\" data-game=\"{game}\">{action}</button></div><button type=\"button\" class=\"favorite\" data-favorite=\"{game}\" aria-label=\"Favorito: {}\" aria-pressed=\"{pressed}\">{mark}</button></article>",
        node_style(n),
        artwork(n),
        escape(&n.title),
        escape(&n.text),
        escape(&n.title)
    )
}
pub fn document(design: &Design, view: View, preview: bool) -> String {
    document_with_appearance(design, view, preview, &Appearance::default())
}
pub fn document_with_appearance(
    design: &Design,
    view: View,
    preview: bool,
    appearance: &Appearance,
) -> String {
    let t = &design.theme;
    let settings = &appearance.settings;
    let mut out = String::with_capacity(16_000);
    let css = page_vars(t, settings);
    write!(out,"<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; base-uri 'none'; form-action 'none'\"><title>{}</title><style>{SURFACE_CSS}</style></head><body class=\"layout-{} font-{}\" style=\"{css}\">",escape(&t.brand),layout(t.layout),font(settings.font.unwrap_or(t.font))).unwrap();
    if settings.enabled {
        if let Some(image) = &appearance.image {
            write!(out,"<div class=\"page-backdrop\" aria-hidden=\"true\" style=\"--backdrop-fit:{};--backdrop-position:{};--backdrop-opacity:{}\"><img alt=\"\" src=\"{}\"></div>",settings.fit.css(),settings.position.css(),1.-f64::from(settings.shade)/100.,escape(image)).unwrap();
        }
    }
    write!(
        out,
        "<main id=\"surface\" class=\"{}\">",
        if view == View::Lobby {
            "lobby"
        } else {
            "panel"
        }
    )
    .unwrap();
    let mut ctx = Ctx {
        preview,
        site: None,
    };
    for n in design.nodes(view) {
        render_node(&mut out, n, t, &mut ctx);
    }
    out.push_str("</main></body></html>");
    out
}

/// Variables de la página (tema y ajustes globales).
fn page_vars(t: &Theme, settings: &AppearanceSettings) -> String {
    let button = t.button_color.as_deref().unwrap_or(&t.accent);
    let glow = t.glow_color.as_deref().unwrap_or(&t.accent);
    let mut css = format!(
        "--accent:{};--accent-ink:{};--button:{};--button-ink:{};--glow:{};--page:{};--surface:{};--ink:{};--radius:{}px;--text-scale:{};",
        t.accent,
        accent_ink(&t.accent),
        button,
        accent_ink(button),
        glow,
        t.background,
        t.surface,
        t.ink,
        settings.radius.unwrap_or(t.radius),
        f64::from(settings.scale) / 100.
    );
    if let Some(weight) = settings.weight {
        write!(css, "--global-weight:{weight};").unwrap();
    }
    css
}

/// Sitio publicado: (index.html, maintenance.html, hoja de estilos). El HTML no lleva estilos en línea
/// (la hoja va en `/<stylesheet>`) y suma el runtime de la plataforma (`/site.js`, `/site.css`).
pub struct SitePages {
    pub index: String,
    pub maintenance: String,
    pub stylesheet: String,
}
pub fn site(
    design: &Design,
    appearance: &Appearance,
    title: &str,
    stylesheet_path: &str,
) -> SitePages {
    let t = &design.theme;
    let settings = &appearance.settings;
    let mut sheet = String::with_capacity(SURFACE_CSS.len() + 4096);
    sheet.push_str(SURFACE_CSS);
    write!(sheet, "body{{{}}}", page_vars(t, settings)).unwrap();
    let body_class = format!(
        "layout-{} font-{}",
        layout(t.layout),
        font(settings.font.unwrap_or(t.font))
    );
    let head = |title: &str| {
        format!(
            "<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><link rel=\"stylesheet\" href=\"{}\"><link rel=\"stylesheet\" href=\"/site.css\">",
            escape(title),
            escape(stylesheet_path)
        )
    };
    let mut index = head(title);
    index.push_str("<script src=\"/site.js\" defer></script></head>");
    write!(index, "<body class=\"{body_class}\">").unwrap();
    if settings.enabled
        && let Some(image) = &appearance.image
    {
        write!(
            sheet,
            ".page-backdrop{{--backdrop-fit:{};--backdrop-position:{};--backdrop-opacity:{}}}",
            settings.fit.css(),
            settings.position.css(),
            1. - f64::from(settings.shade) / 100.
        )
        .unwrap();
        write!(
            index,
            "<div class=\"page-backdrop\" aria-hidden=\"true\"><img alt=\"\" src=\"{}\"></div>",
            escape(image)
        )
        .unwrap();
    }
    index.push_str("<main id=\"surface\" class=\"lobby\">");
    {
        let mut ctx = Ctx {
            preview: false,
            site: Some(&mut sheet),
        };
        for n in design.nodes(View::Lobby) {
            render_node(&mut index, n, t, &mut ctx);
        }
    }
    index.push_str("</main></body></html>");
    let mut maintenance = head(title);
    write!(
        maintenance,
        "</head><body class=\"{body_class}\"><main id=\"surface\" class=\"lobby\"><section class=\"component hero\"><div class=\"hero-copy\"><span class=\"eyebrow\">{}</span><h1>Volvemos en breve</h1><p>Estamos haciendo mejoras en el sitio. Tu saldo está a salvo.</p></div></section></main></body></html>",
        escape(&t.brand)
    )
    .unwrap();
    SitePages {
        index,
        maintenance,
        stylesheet: sheet,
    }
}

/// Imágenes de la biblioteca que usa un diseño (ids `<hash>.<ext>`).
pub fn site_media(design: &Design, appearance: &Appearance) -> Vec<String> {
    fn walk(nodes: &[Component], out: &mut Vec<String>) {
        for n in nodes {
            if !n.hidden {
                if let Some(a) = &n.asset
                    && n.image.is_none()
                    && crate::media::valid_asset(a)
                    && !out.contains(a)
                {
                    out.push(a.clone());
                }
                walk(&n.children, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(design.nodes(View::Lobby), &mut out);
    if let Some(image) = &appearance.image
        && let Some(id) = image.strip_prefix("/media/objects/")
        && crate::media::valid_asset(id)
        && !out.iter().any(|x| x == id)
    {
        out.push(id.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rendering_escapes_user_text() {
        let mut d = crate::presets::design("ember").unwrap();
        d.theme.brand = "<script>alert(1)</script>".into();
        d.lobby[1].title = "<img src=x onerror=alert(1)>".into();
        let html = document(&d, View::Lobby, false);
        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img src=x"));
        assert!(html.contains("&lt;script&gt;"));
    }
    #[test]
    fn hidden_not_exported() {
        let mut d = crate::presets::design("ember").unwrap();
        d.lobby[1].hidden = true;
        assert!(!document(&d, View::Lobby, false).contains("id=\"hero\""));
        assert!(document(&d, View::Lobby, true).contains("data-hidden=\"true\""));
    }
    #[test]
    fn site_mode_has_no_inline_styles_and_runtime_marks() {
        for p in crate::presets::PRESETS {
            let mut d = crate::presets::design(p.id).unwrap();
            d.theme.brand = "<b>Casa</b>".into();
            d.lobby[1].style.color = Some("#ff0000".into());
            let pages = site(
                &d,
                &Appearance::default(),
                "Pampa \"Royal\"",
                "/styles-1.css",
            );
            for html in [&pages.index, &pages.maintenance] {
                assert!(!html.contains("style="), "{}: estilos en línea", p.id);
                assert!(!html.contains("<style"), "{}", p.id);
                assert!(!html.contains("<b>Casa"), "escapado");
                assert!(html.contains("href=\"/styles-1.css\""));
                assert!(html.contains("<title>Pampa &quot;Royal&quot;</title>"));
            }
            assert!(pages.index.contains("<script src=\"/site.js\" defer>"));
            assert!(pages.index.contains("data-site-login"), "{}", p.id);
            assert!(pages.index.contains("data-site-account"));
            assert!(pages.index.contains("data-site-currency"));
            assert!(pages.index.contains("data-site-games"), "{}", p.id);
            assert!(!pages.index.contains("data-catalog-card"));
            assert!(!pages.maintenance.contains("site.js"));
            assert!(pages.maintenance.contains("Volvemos en breve"));
            assert!(pages.stylesheet.contains("body{--accent:"));
            assert!(
                pages
                    .stylesheet
                    .contains(&format!("#{}{{--node-ink:#ff0000;}}", d.lobby[1].id))
            );
            assert!(
                pages
                    .stylesheet
                    .contains("/fonts/barlow-400-3914af46.woff2")
            );
        }
    }
    #[test]
    fn site_media_lists_library_assets_once() {
        let d = crate::presets::design("aureum").unwrap();
        let mut a = Appearance::default();
        let media = site_media(&d, &a);
        assert!(!media.is_empty(), "el hero de aureum");
        assert!(media.iter().all(|m| crate::media::valid_asset(m)));
        let mut sorted = media.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), media.len());
        a.image = Some(format!("/media/objects/{}", "b".repeat(40) + ".png").into());
        assert!(site_media(&d, &a).contains(&format!("{}.png", "b".repeat(40))));
        a.image = Some("data:image/png;base64,AAAA".into());
        assert_eq!(site_media(&d, &a), media);
    }
    #[test]
    fn all_templates_render_both_views() {
        for p in crate::presets::PRESETS {
            let d = crate::presets::design(p.id).unwrap();
            for view in [View::Lobby, View::Panel] {
                assert!(document(&d, view, false).contains("id=\"surface\""));
            }
        }
    }
}
