// The desktop shell's commands, simulated in the browser (`npm run dev:launcher`). State lives in localStorage.
import type { Instance, Overview } from './tauri';

const KEY = 'jar-launcher-mock';
type Saved = { instances: Instance[]; last: string | null };

const load = (): Saved => JSON.parse(localStorage.getItem(KEY) ?? '{"instances":[],"last":null}');
const save = (saved: Saved) => localStorage.setItem(KEY, JSON.stringify(saved));
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Same rule as the desktop shell and the runner. */
const validName = (name: string) => /^[a-z0-9_-]{1,40}$/.test(name);

export async function call(command: string, args: Record<string, unknown> = {}): Promise<unknown> {
    const saved = load();
    const name = String(args.name ?? '');
    switch (command) {
        case 'list_instances':
            // `?nolocal` in the address shows the page as it looks where no runner can start.
            return {
                ...saved,
                home: '/home/me',
                local_runtime: !location.search.includes('nolocal'),
            } satisfies Overview;
        case 'add_local':
        case 'add_remote': {
            if (!validName(name)) {
                throw new Error('The name must be 1-40 characters of a-z, 0-9, `-` or `_`.');
            }
            if (saved.instances.some((i) => i.name === name)) {
                throw new Error(`An instance named \`${name}\` exists already.`);
            }
            if (command === 'add_local') {
                if (!String(args.root).trim()) {
                    throw new Error('Enter a root directory.');
                }
                saved.instances.push({
                    name,
                    kind: 'local',
                    root: String(args.root).trim(),
                    port: 20000 + saved.instances.length,
                });
            } else {
                const address = String(args.address)
                    .trim()
                    .replace(/^http:\/\//, '')
                    .replace(/\/$/, '');
                if (!address || /[\s/]/.test(address)) {
                    throw new Error('Enter an address like `192.168.1.5` or `192.168.1.5:8001`.');
                }
                saved.instances.push({
                    name,
                    kind: 'remote',
                    address: address.includes(':') ? address : `${address}:8000`,
                });
            }
            return save(saved);
        }
        case 'remove_instance':
            saved.instances = saved.instances.filter((i) => i.name !== name);
            if (saved.last === name) {
                saved.last = null;
            }
            return save(saved);
        case 'open_instance': {
            await sleep(900);
            // The desktop shell would navigate to the runner here. Names starting with `fail` show the error path.
            if (name.startsWith('fail')) {
                throw new Error('The runner did not start within 90 s. (mock)');
            }
            saved.last = name;
            save(saved);
            throw new Error(`Mock mode: the desktop app would open "${name}" now.`);
        }
        case 'check_remote':
            // Mock: addresses containing `down` do not answer.
            await sleep(400);
            return !JSON.stringify(saved.instances.find((i) => i.name === name)).includes('down');
        default:
            throw new Error(`Unknown command ${command}`);
    }
}
