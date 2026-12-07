// Start page of the desktop app (leucobryum-desktop). Run `npm run build:launcher`.
// `npm run dev:launcher` serves it with hot reload; outside the desktop app the shell's commands are mocked.
// The result in `dist-launcher/` is copied to the desktop repo's `ui/` by its `make ui`.
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import { fileURLToPath, URL } from 'node:url';
import { defineConfig } from 'vite-plus';

export default defineConfig({
    // Own dependency cache: Vite servers that share one overwrite each other's optimized dependencies (504 Outdated Optimize Dep).
    cacheDir: fileURLToPath(new URL('./node_modules/.vite-launcher', import.meta.url)),
    root: fileURLToPath(new URL('./launcher', import.meta.url)),
    base: './',
    plugins: [vue(), tailwindcss()],
    resolve: { alias: { '@': fileURLToPath(new URL('./resources/js', import.meta.url)) } },
    server: { host: 'localhost', port: 5175, strictPort: true },
    build: { outDir: fileURLToPath(new URL('./dist-launcher', import.meta.url)), emptyOutDir: true },
});
