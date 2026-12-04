export type Theme = 'system' | 'light' | 'dark';

const KEY = 'jar-theme';
const order: Theme[] = ['system', 'light', 'dark'];

export function getTheme(): Theme {
    const stored = localStorage.getItem(KEY);
    return order.includes(stored as Theme) ? (stored as Theme) : 'system';
}

/** The design tokens switch on a `dark` class on an ancestor, so set it on <html>. */
export function applyTheme(theme: Theme): void {
    const dark = theme === 'dark' || (theme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
    document.documentElement.classList.toggle('dark', dark);
}

export function setTheme(theme: Theme): void {
    localStorage.setItem(KEY, theme);
    applyTheme(theme);
}

export function nextTheme(theme: Theme): Theme {
    return order[(order.indexOf(theme) + 1) % order.length];
}

export function initTheme(): void {
    applyTheme(getTheme());
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => applyTheme(getTheme()));
}
