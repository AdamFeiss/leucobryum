import { Button } from '@/components/ui/button';
import type { Meta, StoryObj } from '@storybook/vue3-vite';
import { toast } from 'vue-sonner';
import { Toaster } from '.';

const meta = {
    title: 'UI/Sonner',
    component: Toaster,
    args: { richColors: true, closeButton: true, position: 'bottom-right' },
    render: (args) => ({
        components: { Button, Toaster },
        setup: () => ({
            args,
            show: () =>
                toast.error('Error in agents', {
                    description: 'Run failed run=3',
                    action: { label: 'Logs', onClick: () => undefined },
                }),
        }),
        template: `
            <div style="min-height: 12rem">
                <Button @click="show">Show runtime error</Button>
                <Toaster v-bind="args" />
            </div>`,
    }),
} satisfies Meta<typeof Toaster>;
export default meta;
type Story = StoryObj<typeof meta>;

export const RuntimeError: Story = {};
