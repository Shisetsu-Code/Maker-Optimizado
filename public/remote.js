// Modo Plataforma: el diseño de un casino vive en la plataforma, no en este navegador.
// El portal abre Maker con `#plataforma=<origen>&token=ed_…` (token de edición de 30 minutos, atado a una variante).
// El token se saca de la barra al leerlo. Guardar usa `If-Match` con la revisión editada: si otra persona guardó
// antes, la plataforma responde 409 y no se pisa nada.

const allowedOrigin = origin => {
  try {
    const u = new URL(origin);
    if (u.origin !== origin) return false;
    return u.protocol === 'https:' || (u.protocol === 'http:' && ['127.0.0.1', 'localhost', '[::1]'].includes(u.hostname));
  } catch { return false; }
};

/** Lee y borra de la URL los datos del modo Plataforma. `null` si Maker se abrió solo. */
export function remoteFromHash() {
  const params = new URLSearchParams(location.hash.slice(1));
  const origin = params.get('plataforma'), token = params.get('token');
  if (!origin && !token) return null;
  history.replaceState(null, '', location.pathname + location.search);
  if (!origin || !allowedOrigin(origin) || !/^ed_[A-Za-z0-9_-]{20,64}$/.test(token || '')) throw Error('El enlace de edición no es válido: abrilo de nuevo desde el portal.');
  return { origin, token };
}

const fail = async (response) => {
  const data = await response.json().catch(() => ({}));
  const code = data.error?.code;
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
  try { response = await fetch(`${remote.origin}/editor/v1/design`, { method, headers, body, mode: 'cors', credentials: 'omit', cache: 'no-store' }); }
  catch { throw Error('Sin conexión con la plataforma.'); }
  if (!response.ok) throw await fail(response);
  return response.json();
}

/** `{workspace, rev, template, casino: {name}}`. `workspace` es null si todavía no se guardó nada. */
export const remoteLoad = remote => call(remote, 'GET');

/** Guarda el proyecto (texto JSON de `studio.snapshot()`) sobre la revisión `rev`. Devuelve la revisión nueva. */
export async function remoteSave(remote, json, rev) {
  const r = await call(remote, 'PUT', `{"workspace":${json}}`, rev);
  return r.rev;
}
