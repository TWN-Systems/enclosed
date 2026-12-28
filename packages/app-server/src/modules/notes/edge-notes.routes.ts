import type { Context, ServerInstance } from '../app/server.types';

type EdgeBinding = { fetch: (request: Request) => Promise<Response> };
type EdgeEnv = { ENCLOSED_NOTES_EDGE_ENABLED?: string; ENCLOSED_NOTES_EDGE?: EdgeBinding };

function unavailable() {
  return new Response(JSON.stringify({ error: { code: 'note.unavailable', message: 'Note service unavailable' } }), {
    status: 503,
    headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store, private', 'Referrer-Policy': 'no-referrer' },
  });
}

function invalid() {
  return new Response(JSON.stringify({ error: { code: 'server.invalid_request.params', message: 'Invalid request' } }), {
    status: 400,
    headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store, private', 'Referrer-Policy': 'no-referrer' },
  });
}

async function forward(c: Context, path: string) {
  const env = c.env as EdgeEnv | undefined;
  const config = c.get('config');
  // Existing authentication is instance-wide. Do not turn this into
  // multitenant Webfold authorization by accepting a caller-supplied header.
  if (env?.ENCLOSED_NOTES_EDGE_ENABLED !== 'true' || !env.ENCLOSED_NOTES_EDGE
      || !config.public.isAuthenticationRequired
      || config.authentication.jwtSecret.length < 32
      || config.authentication.jwtSecret === 'change-me'
      || config.public.isSettingNoExpirationAllowed
      || config.notes.maxEncryptedPayloadLength !== 1048576) {
    return unavailable();
  }
  if (c.req.method === 'POST' && c.get('isAuthenticated') !== true) {
    return new Response(JSON.stringify({ error: { code: 'auth.unauthorized', message: 'Unauthorized' } }), {
      status: 401, headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store, private', 'Referrer-Policy': 'no-referrer' },
    });
  }
  if (new URL(c.req.url).search || c.req.header('content-encoding')) {
    return invalid();
  }
  const headers = new Headers();
  headers.set('x-enclosed-authorized', c.get('isAuthenticated') === true ? '1' : '0');
  if (c.req.method === 'POST') {
    headers.set('Content-Type', c.req.header('content-type') ?? '');
  }
  try {
    // Construct a new request; never forward cookies, bearer credentials,
    // browser-supplied trust headers, query strings, or URL fragments.
    const init: RequestInit & { duplex?: 'half' } = { method: c.req.method, headers };
    if (c.req.method === 'POST') {
      init.body = c.req.raw.body;
      init.duplex = 'half'; // required by Node's streaming Request; ignored by runtimes without this option
    }
    const request = new Request('https://notes.internal' + path, init);
    return await env.ENCLOSED_NOTES_EDGE.fetch(request);
  } catch {
    // No fallback: an encrypted note create/read may already have committed.
    return unavailable();
  }
}
export function registerEdgeNotesRoutes({ app }: { app: ServerInstance }) {
  app.post('/api/notes', async (c, next) => {
    const env = c.env as EdgeEnv | undefined;
    if (env?.ENCLOSED_NOTES_EDGE_ENABLED !== 'true') { await next(); return; }
    return forward(c, '/api/notes');
  });
  app.get('/api/notes/:noteId', async (c, next) => {
    const id = c.req.param('noteId');
    if (!id.startsWith('r1_')) { await next(); return; }
    if (!/^r1_[0-9a-f]{64}$/.test(id)) return invalid();
    return forward(c, '/api/notes/' + id);
  });
  app.get('/api/notes/:noteId/exists', async (c, next) => {
    const id = c.req.param('noteId');
    if (!id.startsWith('r1_')) { await next(); return; }
    if (!/^r1_[0-9a-f]{64}$/.test(id)) return invalid();
    return forward(c, '/api/notes/' + id + '/exists');
  });
}
