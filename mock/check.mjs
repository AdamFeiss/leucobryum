// Finds props that the mock server and the real Rust server do not agree on.
//   npm run dev:mock                     (mock, http://localhost:5174)
//   cargo run -- jar:start ...           (real runner, http://127.0.0.1:8000)
//   npm run mock:check [real-url] [mock-url]
// A prop the real server sends and the mock lacks is only reported when the frontend source mentions its name:
// the mock needs what the pages read. Empty arrays and null values carry no shape, so they are skipped. Fill the real database for a stricter check.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const [real = 'http://127.0.0.1:8000', mock = 'http://localhost:5174'] = process.argv.slice(2);

/** The page object of a full HTML response: the real server answers a bare Inertia request with 409. */
const SHARED = new Set(['.name', '.status', '.head', '.errors']); // added by the Inertia middleware
const read = (dir) =>
    readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
        e.isDirectory()
            ? read(join(dir, e.name))
            : /\.(vue|ts)$/.test(e.name)
              ? [readFileSync(join(dir, e.name), 'utf8')]
              : [],
    );
const source = read('resources/js').join('\n');
const used = (path) => new RegExp(`\\b${path.slice(path.lastIndexOf('.') + 1)}\\b`).test(source);

async function page(base, path) {
    const res = await fetch(base + path, { headers: { Accept: 'text/html' } });
    if (!res.ok) {
        throw new Error(`${base}${path} answered ${res.status}`);
    }
    const match = /<script data-page="app" type="application\/json">(.*?)<\/script>/s.exec(await res.text());
    if (!match) {
        throw new Error(`${base}${path} has no Inertia page`);
    }
    return JSON.parse(match[1]);
}

/** Paths of every key below `value`, `[]` marks array elements. */
function paths(value, prefix = '', out = new Set()) {
    if (Array.isArray(value)) {
        if (value.length) {
            // Union over the elements: one element may have a key another one lacks.
            for (const item of value) {
                paths(item, `${prefix}[]`, out);
            }
        }
    } else if (value && typeof value === 'object') {
        for (const [key, item] of Object.entries(value)) {
            out.add(`${prefix}.${key}`);
            // Event payloads and the raw Jira ticket are free-form JSON: the key is the contract, not what is inside.
            if (key !== 'payload' && key !== 'raw') {
                paths(item, `${prefix}.${key}`, out);
            }
        }
    }
    return out;
}

const firstRunId = async (base) => (await page(base, '/')).props.runs?.[0]?.id;
const routes = ['/', '/inbox', '/runs/new', '/logs', '/settings'];
let drift = 0;

async function compare(label, realPath, mockPath) {
    const [a, b] = await Promise.all([page(real, realPath), page(mock, mockPath)]);
    if (a.component !== b.component) {
        console.log(`${label}: component ${a.component} (real) vs ${b.component} (mock)`);
        drift++;
        return;
    }
    const realPaths = paths(a.props);
    const mockPaths = paths(b.props);
    // Only report a path as missing when its parent exists on both sides, so empty lists do not cause noise.
    const comparable = (p, other) => {
        const parent = p.slice(0, p.lastIndexOf('.'));
        return parent === '' || other.has(parent) || parent.endsWith('[]');
    };
    const missing = [...realPaths].filter(
        (p) => !mockPaths.has(p) && comparable(p, mockPaths) && !SHARED.has(p) && used(p),
    );
    const extra = [...mockPaths].filter((p) => !realPaths.has(p) && comparable(p, realPaths) && !SHARED.has(p));
    if (!missing.length && !extra.length) {
        return console.log(`ok     ${label}`);
    }
    drift++;
    console.log(`DRIFT  ${label}`);
    for (const p of missing) {
        console.log(`  mock lacks   ${p}`);
    }
    for (const p of extra) {
        console.log(`  mock has too ${p}`);
    }
}

try {
    for (const route of routes) {
        await compare(route, route, route);
    }
    const [realId, mockId] = await Promise.all([firstRunId(real), firstRunId(mock)]);
    if (realId && mockId) {
        await compare('/runs/{id}', `/runs/${realId}`, `/runs/${mockId}`);
    } else {
        console.log('skip   /runs/{id} (no run on one side)');
    }
} catch (e) {
    console.error(String(e.message ?? e));
    process.exit(2);
}
process.exit(drift ? 1 : 0);
