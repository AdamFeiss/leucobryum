import { createInertiaApp, router } from '@inertiajs/vue3';
import '../css/app.css';
import { reportBrowserErrors, reportVueErrors } from './lib/browser-errors';
import { initTheme } from './theme';

if (typeof window !== 'undefined') {
    initTheme();
    reportBrowserErrors();
}

void createInertiaApp({
    progress: { color: '#2563eb' },
    withApp: reportVueErrors,
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
