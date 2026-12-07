import type { Meta, StoryObj } from '@storybook/vue3-vite';
import { Button } from '.';

const meta = {
    title: 'UI/Button',
    component: Button,
    args: { default: 'Button' },
    argTypes: {
        variant: { control: 'select', options: ['default', 'secondary', 'destructive', 'outline', 'ghost', 'link'] },
        size: { control: 'select', options: ['xs', 'sm', 'default', 'lg', 'icon'] },
    },
    render: (args) => ({
        components: { Button },
        setup: () => ({ args }),
        template: '<Button v-bind="args">{{ args.default }}</Button>',
    }),
} satisfies Meta<typeof Button>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const Secondary: Story = { args: { variant: 'secondary' } };
export const Destructive: Story = { args: { variant: 'destructive' } };
export const Outline: Story = { args: { variant: 'outline' } };
export const Ghost: Story = { args: { variant: 'ghost' } };
export const Small: Story = { args: { size: 'sm' } };
export const Disabled: Story = {
    render: () => ({ components: { Button }, template: '<Button disabled>Button</Button>' }),
};
