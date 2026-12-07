import type { Preview } from '@storybook/vue3-vite';
import '../resources/css/app.css';

// The design tokens switch on a `dark` class on <html>, like the app does.
const preview: Preview = {
    globalTypes: {
        theme: {
            description: 'Theme',
            toolbar: { icon: 'circlehollow', items: ['light', 'dark'], dynamicTitle: true },
        },
    },
    initialGlobals: { theme: 'light' },
    decorators: [
        (story, context) => {
            document.documentElement.classList.toggle('dark', context.globals.theme === 'dark');
            return {
                components: { story },
                template: '<div class="bg-background text-foreground p-4"><story /></div>',
            };
        },
    ],
    parameters: { layout: 'fullscreen' },
};

export default preview;
