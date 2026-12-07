import { router } from '@inertiajs/vue3';
import type { App } from 'vue';
import { toast } from 'vue-sonner';

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

// Identical errors share an id, so a loop updates one toast instead of stacking new ones.
const show = (title: string, error: unknown) => {
    toast.error(title, { id: `${title}:${message(error)}`, description: message(error) });
};

/** Shows errors of the web UI itself as toasts: uncaught exceptions, rejected promises and failed requests. */
export function reportBrowserErrors() {
    window.addEventListener('error', (event) => show('Script error', event.error ?? event.message));
    window.addEventListener('unhandledrejection', (event) => show('Unhandled rejection', event.reason));
    router.on('networkError', (event) => show('Network error', event.detail.error));
    router.on('httpException', (event) =>
        show(`Request failed (${event.detail.response.status})`, 'The server answered with an error page.'),
    );
}

/** Vue catches errors of components and handlers itself, so they never reach `window`. */
export function reportVueErrors(app: App) {
    app.config.errorHandler = (error, _instance, info) => {
        show(`Vue error (${info})`, error);
        console.error(error);
    };
}
