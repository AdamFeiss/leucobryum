import type { StorybookConfig } from '@storybook/vue3-vite';
import tailwindcss from '@tailwindcss/vite';
import { fileURLToPath, URL } from 'node:url';

const config: StorybookConfig = {
    framework: '@storybook/vue3-vite',
    core: { disableTelemetry: true },
    stories: ['../resources/js/**/*.stories.ts'],
    viteFinal: (config) => {
        config.plugins = [...(config.plugins ?? []), tailwindcss()];
        config.resolve = {
            ...config.resolve,
            alias: { ...config.resolve?.alias, '@': fileURLToPath(new URL('../resources/js', import.meta.url)) },
        };
        return config;
    },
};

export default config;
