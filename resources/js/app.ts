import { createInertiaApp, router } from '@inertiajs/vue3';
import '../css/app.css';
import { initTheme } from './theme';

if (typeof window !== 'undefined') {
    initTheme();
}

void createInertiaApp({
    progress: { color: '#2563eb' },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
