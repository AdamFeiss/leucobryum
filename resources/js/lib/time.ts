/** "just now", "5m ago", "3h ago", "2d ago". */
export function ago(iso: string | null | undefined): string {
    if (!iso) {
        return '';
    }
    const seconds = Math.max(0, (Date.now() - new Date(iso).getTime()) / 1000);
    if (seconds < 45) {
        return 'just now';
    }
    if (seconds < 3600) {
        return `${Math.round(seconds / 60)}m ago`;
    }
    if (seconds < 86400) {
        return `${Math.round(seconds / 3600)}h ago`;
    }
    return `${Math.round(seconds / 86400)}d ago`;
}

/** "3d 4h", "2h 5m", "7m". */
export function duration(seconds: number): string {
    const d = Math.floor(seconds / 86400);
    const h = Math.floor((seconds % 86400) / 3600);
    const m = Math.floor((seconds % 3600) / 60);
    if (d) {
        return `${d}d ${h}h`;
    }
    if (h) {
        return `${h}h ${m}m`;
    }
    return `${m}m`;
}
