import type { IncomingMessage, ServerResponse } from 'node:http';
import type { Plugin } from 'vite';
import { get, post, reset, tick } from './routes';

const VERSION = 'mock';
const PASS = /^\/(@|resources|node_modules|public|__)|\.[a-z0-9]+$/i;

const readBody = (req: IncomingMessage) =>
    new Promise<Record<string, any>>((resolve) => {
        let raw = '';
        req.on('data', (c) => (raw += c));
        req.on('end', () => {
            try {
                resolve(raw ? JSON.parse(raw) : {});
            } catch {
                resolve({});
            }
        });
    });

/** Serves the app's pages the way the Rust server does (Inertia protocol), with mock data. */
export function mockInertia(): Plugin {
    let errors: Record<string, string> = {};
    return {
        name: 'jar-mock-inertia',
        configureServer(server) {
            setInterval(tick, 3000).unref();
            server.middlewares.use(async (req: IncomingMessage, res: ServerResponse, next) => {
                const url = new URL(req.url ?? '/', 'http://localhost');
                if (url.pathname === '/__mock/reset') {
                    reset();
                    res.statusCode = 303;
                    res.setHeader('Location', '/');
                    return res.end();
                }
                if (PASS.test(url.pathname)) {
                    return next();
                }

                const inertia = req.headers['x-inertia'] === 'true';
                const method = req.method ?? 'GET';
                if (method === 'GET') {
                    const reply = get(url.pathname, url.searchParams);
                    if (reply.json !== undefined) {
                        res.setHeader('Content-Type', 'application/json');
                        return res.end(JSON.stringify(reply.json));
                    }
                    if (reply.notFound) {
                        res.statusCode = 404;
                        return res.end('Not found');
                    }
                    let props = { ...reply.props, errors, name: 'Leucobryum', instance: 'default' };
                    errors = {};
                    // Partial reloads only get the props they ask for.
                    const only = String(req.headers['x-inertia-partial-data'] ?? '')
                        .split(',')
                        .filter(Boolean);
                    if (inertia && only.length && req.headers['x-inertia-partial-component'] === reply.component) {
                        props = Object.fromEntries(
                            Object.entries(props).filter(([k]) => only.includes(k) || k === 'errors'),
                        ) as typeof props;
                    }
                    const page = {
                        component: reply.component,
                        props,
                        url: url.pathname + url.search,
                        version: VERSION,
                    };
                    if (inertia) {
                        res.setHeader('Content-Type', 'application/json');
                        res.setHeader('X-Inertia', 'true');
                        res.setHeader('Vary', 'X-Inertia');
                        return res.end(JSON.stringify(page));
                    }
                    const json = JSON.stringify(page).replace(/</g, '\\u003c');
                    const html = await server.transformIndexHtml(
                        url.pathname,
                        `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Leucobryum (mock)</title>
<script>(function(){var t=localStorage.getItem('jar-theme')||'system';var d=t==='dark'||(t==='system'&&matchMedia('(prefers-color-scheme: dark)').matches);document.documentElement.classList.toggle('dark',d);})();</script>
<script type="module" src="/resources/js/app.ts"></script></head>
<body class="antialiased"><script data-page="app" type="application/json">${json}</script><div id="app"></div></body></html>`,
                    );
                    res.setHeader('Content-Type', 'text/html');
                    return res.end(html);
                }

                const body = await readBody(req);
                const back = new URL(String(req.headers.referer ?? '/'), 'http://localhost');
                const reply = post(url.pathname, body, back.pathname + back.search);
                if (reply.notFound) {
                    res.statusCode = 404;
                    return res.end('Not found');
                }
                if (reply.errors) {
                    errors = reply.errors;
                }
                res.statusCode = 303;
                res.setHeader('Location', reply.redirect ?? '/');
                res.end();
            });
        },
    };
}
