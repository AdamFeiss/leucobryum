/** What the desktop app (leucobryum-desktop) tells a runner page it is shown in. Absent in a normal browser. */
export interface ShellInfo {
    /** Address of the start page. */
    start: string;
    instances: { name: string; kind: 'local' | 'remote' }[];
    current: string | null;
}

export const shell = (): ShellInfo | null => (window as unknown as { __JAR_SHELL__?: ShellInfo }).__JAR_SHELL__ ?? null;

/** Leaves this runner and opens another instance: the start page opens it and stops the local runner of this one. */
export function openInstance(name: string): void {
    const info = shell();
    if (info) {
        window.location.href = `${info.start}?open=${encodeURIComponent(name)}`;
    }
}

export function manageInstances(): void {
    const info = shell();
    if (info) {
        window.location.href = `${info.start}?choose=1`;
    }
}
