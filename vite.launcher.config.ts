// Start page of the desktop app (leucobryum-desktop). Run `npm run build:launcher`.
// `npm run dev:launcher` serves it with hot reload; outside the desktop app the shell's commands are mocked.
// The result in `dist-launcher/` is copied to the desktop repo's `ui/` by its `make ui`.
import { fileURLToPath, URL } from 'node:url';
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import { defineConfig } from 'vite-plus';

export default defineConfig({
    root: fileURLToPath(new URL('./launcher', import.meta.url)),
    base: './',
    plugins: [vue(), tailwindcss()],
    resolve: { alias: { '@': fileURLToPath(new URL('./resources/js', import.meta.url)) } },
    server: { host: 'localhost', port: 5175, strictPort: true },
    build: { outDir: fileURLToPath(new URL('./dist-launcher', import.meta.url)), emptyOutDir: true },
});
