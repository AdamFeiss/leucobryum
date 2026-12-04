import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import { initTheme } from './theme';

initTheme();

void createInertiaApp({
    progress: { color: '#2563eb' },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
