// UI dev server with mock data: no Rust server, no database. Run `npm run dev:mock`.
import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import { fileURLToPath, URL } from 'node:url';
import { defineConfig } from 'vite-plus';
import { mockInertia } from './mock/plugin';

export default defineConfig({
    // Own dependency cache, so it does not clash with the other Vite servers (504 Outdated Optimize Dep).
    cacheDir: fileURLToPath(new URL('./node_modules/.vite-mock', import.meta.url)),
    plugins: [mockInertia(), inertia(), vue(), tailwindcss()],
    resolve: { alias: { '@': fileURLToPath(new URL('./resources/js', import.meta.url)) } },
    server: { host: 'localhost', port: 5174, strictPort: true, open: true },
});
