import { Button } from '@/components/ui/button';
import type { Meta, StoryObj } from '@storybook/vue3-vite';
import { toast } from 'vue-sonner';
import { Toaster } from '.';

// Each story shows its toast on load. The button shows it again after it is closed.
const show = {
    scriptError: () =>
        toast.error('Script error', { description: "Cannot read properties of undefined (reading 'id')" }),
    vueError: () => toast.error('Vue error (render function)', { description: 'Unexpected end of input' }),
    networkError: () => toast.error('Network error', { description: 'Failed to fetch' }),
    requestFailed: () =>
        toast.error('Request failed (500)', { description: 'The server answered with an error page.' }),
    withAction: () =>
        toast.error('Error in agents', {
            description: 'Run failed run=3',
            action: { label: 'Logs', onClick: () => undefined },
        }),
    longText: () =>
        toast.error('Unhandled rejection', {
            description: 'TypeError: NetworkError when attempting to fetch resource. '.repeat(6),
        }),
    warning: () => toast.warning('Jira sync is slow', { description: 'The last poll took 12 s.' }),
    success: () => toast.success('Settings saved'),
};

const meta = {
    title: 'UI/Sonner',
    component: Toaster,
    args: { richColors: true, closeButton: true, position: 'bottom-right' },
    parameters: { layout: 'fullscreen' },
} satisfies Meta<typeof Toaster>;
export default meta;
type Story = StoryObj<typeof meta>;

const story = (fire: () => unknown): Story => ({
    render: (args) => ({
        components: { Button, Toaster },
        setup: () => ({ args, fire }),
        mounted() {
            toast.dismiss();
            fire();
        },
        template: `
            <div style="min-height: 16rem; padding: 1rem">
                <Button variant="outline" @click="fire">Show toast</Button>
                <Toaster v-bind="args" />
            </div>`,
    }),
});

export const ScriptError: Story = story(show.scriptError);
export const VueError: Story = story(show.vueError);
export const NetworkError: Story = story(show.networkError);
export const RequestFailed: Story = story(show.requestFailed);
export const WithAction: Story = story(show.withAction);
export const LongText: Story = story(show.longText);
export const Warning: Story = story(show.warning);
export const Success: Story = story(show.success);
