// UI dev server with mock data: no Rust server, no database. Run `npm run dev:mock`.
import { fileURLToPath, URL } from 'node:url';
import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import { defineConfig } from 'vite-plus';
import { mockInertia } from './mock/plugin';

export default defineConfig({
    plugins: [mockInertia(), inertia(), vue(), tailwindcss()],
    resolve: { alias: { '@': fileURLToPath(new URL('./resources/js', import.meta.url)) } },
    server: { host: 'localhost', port: 5174, strictPort: true, open: true },
});
