import { Button } from '@/components/ui/button';
import type { Meta, StoryObj } from '@storybook/vue3-vite';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '.';

const meta = {
    title: 'UI/DropdownMenu',
    component: DropdownMenu,
    render: () => ({
        components: {
            Button,
            DropdownMenu,
            DropdownMenuContent,
            DropdownMenuItem,
            DropdownMenuLabel,
            DropdownMenuSeparator,
            DropdownMenuTrigger,
        },
        template: `
            <div class="p-8">
                <DropdownMenu>
                    <DropdownMenuTrigger asChild><Button variant="outline">Open menu</Button></DropdownMenuTrigger>
                    <DropdownMenuContent class="w-56">
                        <DropdownMenuLabel>Label</DropdownMenuLabel>
                        <DropdownMenuItem>First</DropdownMenuItem>
                        <DropdownMenuItem>Second</DropdownMenuItem>
                        <DropdownMenuSeparator />
                        <DropdownMenuItem disabled>Disabled</DropdownMenuItem>
                    </DropdownMenuContent>
                </DropdownMenu>
            </div>`,
    }),
} satisfies Meta<typeof DropdownMenu>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const OpenByDefault: Story = {
    render: () => ({
        components: { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger, Button },
        template: `
            <div class="p-8">
                <DropdownMenu :open="true">
                    <DropdownMenuTrigger asChild><Button variant="outline">Open menu</Button></DropdownMenuTrigger>
                    <DropdownMenuContent class="w-56"><DropdownMenuItem>First</DropdownMenuItem></DropdownMenuContent>
                </DropdownMenu>
            </div>`,
    }),
};
