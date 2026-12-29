use crate::{model, presets, render};
use futures_util::StreamExt;
use serde_json::{Value, json};
use worker::*;

const MAX_REQUEST_BYTES: usize = 256 * 1024;
/// Render del sitio publicado: el diseño completo con las imágenes propias del usuario.
const MAX_SITE_BYTES: usize = 25 * 1024 * 1024;
const FONT_LICENSES: [(&str, &str); 3] = [
    (
        "/fonts/licenses/archivo.txt",
        include_str!("../public/fonts/licenses/archivo.txt"),
    ),
    (
        "/fonts/licenses/barlow.txt",
        include_str!("../public/fonts/licenses/barlow.txt"),
    ),
    (
        "/fonts/licenses/oswald.txt",
        include_str!("../public/fonts/licenses/oswald.txt"),
    ),
];

fn json_response(value: Value, status: u16, head: bool) -> Result<Response> {
    let mut response = if head {
        Response::empty()?
    } else {
        Response::from_json(&value)?
    };
    let headers = response.headers_mut();
    headers.set("content-type", "application/json; charset=utf-8")?;
    headers.set("cache-control", "no-store")?;
    headers.set("x-content-type-options", "nosniff")?;
    headers.set("referrer-policy", "no-referrer")?;
    headers.set(
        "content-security-policy",
        "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
    )?;
    Ok(response.with_status(status))
}
fn error(message: &str, status: u16, head: bool) -> Result<Response> {
    json_response(json!({"ok":false,"error":message}), status, head)
}
fn allow(methods: &str) -> Result<Response> {
    let mut r = error("Método no permitido.", 405, false)?;
    r.headers_mut().set("allow", methods)?;
    Ok(r)
}
async fn bounded_body(req: &mut Request) -> std::result::Result<Vec<u8>, u16> {
    bounded_body_max(req, MAX_REQUEST_BYTES).await
}
async fn bounded_body_max(req: &mut Request, max: usize) -> std::result::Result<Vec<u8>, u16> {
    if let Ok(Some(length)) = req.headers().get("content-length")
        && length.parse::<u64>().is_ok_and(|n| n > max as u64)
    {
        return Err(413);
    }
    let mut stream = req.stream().map_err(|_| 400u16)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| 400u16)?;
        if chunk.len() > max.saturating_sub(bytes.len()) {
            return Err(413);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
async fn handle(mut req: Request, env: Env) -> Result<Response> {
    let method = req.method();
    let head = method == Method::Head;
    match req.path().as_str() {
        "/api/v1/health" => {
            if method != Method::Get && !head {
                return allow("GET, HEAD");
            }
            json_response(
                json!({"ok":true,"version":env!("CARGO_PKG_VERSION"),"runtime":"rust-wasm","schema":model::SCHEMA_VERSION}),
                200,
                head,
            )
        }
        "/api/v1/templates" => {
            if method != Method::Get && !head {
                return allow("GET, HEAD");
            }
            json_response(json!({"templates":presets::PRESETS}), 200, head)
        }
        "/api/v1/validate" => {
            if method != Method::Post {
                return allow("POST");
            }
            let bytes = match bounded_body(&mut req).await {
                Ok(b) => b,
                Err(code) => return error("Solicitud inválida o demasiado grande.", code, false),
            };
            let Ok(body) = std::str::from_utf8(&bytes) else {
                return error("UTF-8 inválido.", 400, false);
            };
            match model::decode(body) {
                Ok(_) => json_response(
                    json!({"ok":true,"schema":model::SCHEMA_VERSION}),
                    200,
                    false,
                ),
                Err(_) => error("Proyecto inválido.", 422, false),
            }
        }
        "/api/v1/preview" => {
            if method != Method::Get && !head {
                return allow("GET, HEAD");
            }
            let url = req.url()?;
            let mut id = "ember".to_owned();
            let mut view = model::View::Lobby;
            for (key, value) in url.query_pairs() {
                if key == "template" {
                    id = value.into_owned();
                } else if key == "view" && value == "panel" {
                    view = model::View::Panel;
                }
            }
            let Ok(design) = presets::design(&id) else {
                return error("Plantilla desconocida.", 404, head);
            };
            let mut response = if head {
                Response::empty()?
            } else {
                Response::from_html(render::document(&design, view, false))?
            };
            response
                .headers_mut()
                .set("content-type", "text/html; charset=utf-8")?;
            response.headers_mut().set("content-security-policy","default-src 'none'; style-src 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; frame-ancestors 'self'; base-uri 'none'; form-action 'none'")?;
            response
                .headers_mut()
                .set("cache-control", "public, max-age=300")?;
            response
                .headers_mut()
                .set("x-content-type-options", "nosniff")?;
            response
                .headers_mut()
                .set("referrer-policy", "no-referrer")?;
            Ok(response)
        }
        "/api/v1/site" => {
            if method != Method::Post {
                return allow("POST");
            }
            site(&mut req, &env).await
        }
        path if path == "/api" || path.starts_with("/api/") => {
            error("Ruta no encontrada.", 404, head)
        }
        _ => env.assets("ASSETS")?.fetch_request(req).await,
    }
}
/// Comparación en tiempo constante (mismo largo): no filtra cuánto del token coincide.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Hash corto y estable para el nombre de la hoja de estilos (FNV-1a de 64 bits).
fn short_hash(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// `POST /api/v1/site` (sólo el Publicador de la plataforma, con `RENDER_TOKEN`): arma el sitio publicado
/// de un diseño con el mismo renderizador que el editor.
async fn site(req: &mut Request, env: &Env) -> Result<Response> {
    let expected = env
        .secret("RENDER_TOKEN")
        .map(|s| s.to_string())
        .or_else(|_| env.var("RENDER_TOKEN").map(|v| v.to_string()))
        .ok()
        .filter(|t| t.len() >= 32);
    let Some(expected) = expected else {
        return error("Ruta no encontrada.", 404, false);
    };
    let given = req.headers().get("authorization")?.unwrap_or_default();
    if !same(given.as_bytes(), format!("Bearer {expected}").as_bytes()) {
        return error("No autorizado.", 401, false);
    }
    let content_type = req.headers().get("content-type")?.unwrap_or_default();
    let media_type = content_type.split(';').next().unwrap_or_default().trim();
    if !media_type.eq_ignore_ascii_case("application/json") {
        return error("Se requiere application/json.", 415, false);
    }
    let bytes = match bounded_body_max(req, MAX_SITE_BYTES).await {
        Ok(b) => b,
        Err(code) => return error("Solicitud inválida o demasiado grande.", code, false),
    };
    #[derive(serde::Deserialize)]
    struct Site {
        name: String,
    }
    #[derive(serde::Deserialize)]
    struct Body {
        workspace: Value,
        site: Site,
        template: Option<String>,
    }
    let Ok(body) = serde_json::from_slice::<Body>(&bytes) else {
        return error("Solicitud inválida.", 400, false);
    };
    let Ok(workspace) = model::decode(&body.workspace.to_string()) else {
        return error("Proyecto inválido.", 422, false);
    };
    let id = body
        .template
        .filter(|t| workspace.designs.contains_key(t))
        .unwrap_or_else(|| workspace.active.clone());
    let Some(design) = workspace.designs.get(&id) else {
        return error("El proyecto no tiene ese diseño.", 422, false);
    };
    let title: String = body
        .site
        .name
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    let title = if title.trim().is_empty() {
        design.theme.brand.clone()
    } else {
        title
    };
    let provisional = render::site(design, &workspace.appearance, &title, "/styles.css");
    let sheet_path = format!("/styles-{}.css", short_hash(&provisional.stylesheet));
    let pages = render::site(design, &workspace.appearance, &title, &sheet_path);
    let mut files = serde_json::Map::new();
    files.insert("/index.html".into(), Value::String(pages.index));
    files.insert("/maintenance.html".into(), Value::String(pages.maintenance));
    files.insert(sheet_path, Value::String(pages.stylesheet));
    for (path, text) in FONT_LICENSES {
        files.insert(path.into(), Value::String(text.into()));
    }
    let media = render::site_media(design, &workspace.appearance);
    json_response(
        json!({"ok":true,"template":id,"files":files,"media":media}),
        200,
        false,
    )
}

#[event(fetch)]
pub async fn main(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    match handle(req, env).await {
        Ok(response) => Ok(response),
        Err(_) => {
            console_error!("maker edge error");
            error("Error interno.", 500, false)
        }
    }
}
