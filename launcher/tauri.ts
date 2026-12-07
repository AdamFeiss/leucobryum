/** The commands of the desktop shell (leucobryum-desktop). */
export type Instance = { name: string } & (
    { kind: 'local'; root: string; port: number } | { kind: 'remote'; address: string }
);

export type Overview = {
    instances: Instance[];
    last: string | null;
    home: string | null;
    auto_open?: boolean;
    local_runtime?: boolean;
};

type Invoke = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

const tauri = () => (window as unknown as { __TAURI__?: { core: { invoke: Invoke } } }).__TAURI__;

/** The desktop shell's commands. In the browser dev server they are simulated by `./mock`. */
async function call(command: string, args?: Record<string, unknown>): Promise<unknown> {
    const shell = tauri();
    if (shell) {
        return shell.core.invoke(command, args);
    }
    if (import.meta.env.DEV) {
        return (await import('./mock')).call(command, args);
    }
    throw new Error('This page runs inside the desktop app.');
}

export const inTauri = () => Boolean(tauri()) || import.meta.env.DEV;
export const listInstances = () => call('list_instances') as Promise<Overview>;
export const addLocal = (name: string, root: string) => call('add_local', { name, root }) as Promise<void>;
export const addRemote = (name: string, address: string) => call('add_remote', { name, address }) as Promise<void>;
export const removeInstance = (name: string) => call('remove_instance', { name }) as Promise<void>;
export const openInstance = (name: string) => call('open_instance', { name }) as Promise<void>;
export const checkRemote = (name: string) => call('check_remote', { name }) as Promise<boolean>;
