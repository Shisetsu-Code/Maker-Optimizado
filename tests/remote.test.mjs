import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import * as platform from '../public/remote.js';

const editor = 'https://editor.example';
const portal = 'https://portal.example';
const token = 'ed_' + 'a'.repeat(43);

test('only exact HTTPS origins are trusted, with a local-only development exception', () => {
  const allows = origin => platform.allowedOrigin(origin, editor, [portal]);
  assert.ok(allows(editor));
  assert.ok(allows(portal));
  for (const other of ['https://other.example', portal + '/', portal + ':8443',
    'http://portal.example', 'https://user@portal.example', 'http://127.0.0.1:8080', 'null']) {
    assert.equal(allows(other), false, other);
  }
  assert.ok(platform.allowedOrigin('http://127.0.0.1:8080', 'http://127.0.0.1:8787'));
  assert.equal(platform.allowedOrigin('http://127.0.0.1:8080', 'http://editor.example'), false);
});

test('the static connection policy matches the configured platform origins', async () => {
  const headers = await readFile(new URL('../public/_headers', import.meta.url), 'utf8');
  const sources = headers.match(/connect-src ([^;]+)/)[1].trim().split(/\s+/);
  for (const origin of platform.PLATFORM_ORIGINS) {
    assert.equal(new URL(origin).protocol, 'https:');
    assert.equal(new URL(origin).origin, origin);
    assert.ok(!origin.includes('*'));
  }
  assert.deepEqual(sources.sort(), ["'self'", 'http://127.0.0.1:*', ...platform.PLATFORM_ORIGINS].sort());
});

test('remote links are unambiguous and scrubbed even when invalid', () => {
  const hash = '#plataforma=' + editor + '&token=' + token;
  const read = fragment => {
    const url = new URL(editor + '/?lang=es' + fragment);
    let cleaned;
    try {
      return platform.remoteFromHash(url, { replaceState: (_, __, path) => { cleaned = String(path); } });
    } finally {
      assert.equal(cleaned, editor + '/?lang=es');
    }
  };
  assert.deepEqual(read(hash), {origin: editor, token});
  for (const fragment of ['#token=', '#plataforma=', hash + '&token=' + token,
    hash + '&plataforma=' + editor, '#plataforma=' + portal + '&token=' + token]) {
    assert.throws(() => read(fragment), /no es válido/);
  }
  assert.equal(platform.remoteFromHash(new URL(editor + '/#section'), {}), null);
});

test('platform reads and writes validate revisions and never follow redirects', async t => {
  const session = {origin: editor, token};
  let data = {workspace: null, rev: 0};
  const fetch = t.mock.method(globalThis, 'fetch', async () => Response.json(data));
  assert.deepEqual(await platform.remoteLoad(session), data);
  for (const rev of [null, undefined, -1, 1.5, '0', Number.MAX_SAFE_INTEGER + 1]) {
    await assert.rejects(platform.remoteSave(session, '{}', rev));
  }
  assert.equal(fetch.mock.callCount(), 1);
  data = {rev: 1};
  assert.equal(await platform.remoteSave(session, '{}', 0), 1);
  assert.equal(fetch.mock.calls[1].arguments[1].headers['if-match'], '0');
  for (const {arguments: [, options]} of fetch.mock.calls) {
    assert.equal(options.redirect, 'error');
    assert.equal(options.credentials, 'omit');
    assert.equal(options.cache, 'no-store');
    assert.equal(options.referrerPolicy, 'no-referrer');
  }
  for (data of [{}, {rev: 1}, {workspace: null, rev: '1'}, {workspace: false, rev: 1}, {ok: false, workspace: null, rev: 1}]) {
    await assert.rejects(platform.remoteLoad(session));
  }
  data = {};
  await assert.rejects(platform.remoteSave(session, '{}', 1));
});

test('platform limits apply to streamed responses even without Content-Length', async t => {
  const session = {origin: editor, token};
  const reply = () => Response.json({rev: 2, extra: 'x'.repeat(70 * 1024)});
  const fetch = t.mock.method(globalThis, 'fetch', reply);
  await assert.rejects(platform.remoteSave(session, '{}', 1), /demasiado grande/);
  fetch.mock.mockImplementation(() => Response.json({rev: 0, workspace: null}, {
    headers: {'content-length': String(30 * 1024 * 1024)}
  }));
  await assert.rejects(platform.remoteLoad(session), /demasiado grande/);
});
