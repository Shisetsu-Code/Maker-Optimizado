// Modo Plataforma: el diseño de un casino vive en la plataforma, no en este navegador.
// El portal abre Maker con `#plataforma=<origen>&token=ed_…` (token de edición de 30 minutos, atado a una variante).
// El token se saca de la barra al leerlo. Guardar usa `If-Match` con la revisión editada: si otra persona guardó
// antes, la plataforma responde 409 y no se pisa nada.

// Orígenes HTTPS exactos de confianza. Mantener en sintonía con connect-src en _headers.
export const PLATFORM_ORIGINS = Object.freeze([]);
const MAX_DESIGN = 24 * 1024 * 1024;
const MAX_RECEIPT = 64 * 1024;
const validRevision = rev => Number.isSafeInteger(rev) && rev >= 0;
const invalidResponse = () => Error('Respuesta de la plataforma no válida. Volvé a abrir el editor desde el portal.');

export function allowedOrigin(origin, editorOrigin, trusted = PLATFORM_ORIGINS) {
  try {
    const u = new URL(origin);
    if (u.origin !== origin) return false;
    if (u.protocol === 'https:') return origin === editorOrigin || trusted.includes(origin);
    const editor = new URL(editorOrigin);
    return u.protocol === 'http:' && editor.protocol === 'http:' &&
      ['127.0.0.1', 'localhost', '[::1]'].includes(editor.hostname) &&
      (u.hostname === '127.0.0.1' || origin === editorOrigin);
  } catch { return false; }
}

/** Lee y borra de la URL los datos del modo Plataforma. `null` si Maker se abrió solo. */
export function remoteFromHash(location = window.location, history = window.history) {
  const params = new URLSearchParams(location.hash.slice(1));
  if (!params.has('plataforma') && !params.has('token')) return null;
  const clean = new URL(location.href);
  clean.hash = '';
  history.replaceState(null, '', clean.href);
  const origins = params.getAll('plataforma'), tokens = params.getAll('token');
  const [origin] = origins, [token] = tokens;
  if (origins.length !== 1 || tokens.length !== 1 || !allowedOrigin(origin, location.origin) ||
      !/^ed_[A-Za-z0-9_-]{20,64}$/.test(token)) {
    throw Error('El enlace de edición no es válido: abrilo de nuevo desde el portal.');
  }
  return { origin, token };
}

// El tamaño declarado es opcional. Contamos también los bytes que entrega el navegador.
async function readJSON(response, limit) {
  if (!response.body) throw invalidResponse();
  const reader = response.body.getReader();
  const decoder = new TextDecoder('utf-8', {fatal: true});
  const tooLarge = () => Error('La respuesta de la plataforma es demasiado grande.');
  let size = 0, text = '';
  try {
    if (Number(response.headers.get('content-length')) > limit) throw tooLarge();
    while (true) {
      const {value, done} = await reader.read();
      if (done) break;
      size += value.byteLength;
      if (size > limit) throw tooLarge();
      text += decoder.decode(value, {stream: true});
    }
    try { return JSON.parse(text + decoder.decode()); }
    catch { throw invalidResponse(); }
  } finally {
    await reader.cancel().catch(() => {});
    reader.releaseLock();
  }
}

const fail = async (response) => {
  const data = await readJSON(response, MAX_RECEIPT).catch(() => null);
  const code = data?.error?.code;
  if (response.status === 401) return Object.assign(Error('La sesión de edición venció: volvé a abrir el editor desde el portal.'), { name: 'ExpiredError' });
  if (response.status === 409 || code === 'CONFLICT') return Object.assign(Error('Otra persona guardó cambios en este diseño. Exportá tus cambios y recargá desde el portal.'), { name: 'ConflictError' });
  if (response.status === 413) return Error('El diseño es demasiado grande para guardarlo (máximo 20 MiB). Usá imágenes más livianas.');
  return Error('No se pudo comunicar con la plataforma.');
};

async function call(remote, method, body, rev) {
  const headers = { authorization: `Bearer ${remote.token}` };
  if (body !== undefined) headers['content-type'] = 'application/json';
  if (rev !== undefined) headers['if-match'] = String(rev);
  let response;
  try {
    response = await fetch(`${remote.origin}/editor/v1/design`, {
      method, headers, body, mode: 'cors', credentials: 'omit', cache: 'no-store',
      redirect: 'error', referrerPolicy: 'no-referrer', signal: AbortSignal.timeout(60000)
    });
  }
  catch { throw Error('Sin conexión con la plataforma.'); }
  if (!response.ok) throw await fail(response);
  const data = await readJSON(response, method === 'GET' ? MAX_DESIGN : MAX_RECEIPT);
  if (data?.ok === false || !validRevision(data?.rev)) throw invalidResponse();
  return data;
}

/** `{workspace, rev, template, casino: {name}}`. `workspace` es null si todavía no se guardó nada. */
export async function remoteLoad(remote) {
  const data = await call(remote, 'GET');
  if (data.workspace !== null && (typeof data.workspace !== 'object' || Array.isArray(data.workspace))) {
    throw invalidResponse();
  }
  return data;
}

/** Guarda el proyecto (texto JSON de `studio.snapshot()`) sobre la revisión `rev`. Devuelve la revisión nueva. */
export async function remoteSave(remote, json, rev) {
  if (!validRevision(rev)) throw invalidResponse();
  const r = await call(remote, 'PUT', `{"workspace":${json}}`, rev);
  return r.rev;
}
