import { Sidebar, SidebarHeader, SidebarProvider } from '@/components/ui/sidebar';
import type { Meta, StoryObj } from '@storybook/vue3-vite';
import InstanceSwitcher from './InstanceSwitcher.vue';

// The switcher needs the sidebar around it.
const meta = {
    title: 'Layout/InstanceSwitcher',
    component: InstanceSwitcher,
    args: { current: 'team-a', names: ['default', 'team-a', 'team-b'], canManage: true },
    render: (args) => ({
        components: { InstanceSwitcher, Sidebar, SidebarHeader, SidebarProvider },
        setup: () => ({ args }),
        template: `
            <SidebarProvider style="min-height: 22rem">
                <Sidebar class="absolute">
                    <SidebarHeader><InstanceSwitcher v-bind="args" /></SidebarHeader>
                </Sidebar>
            </SidebarProvider>`,
    }),
} satisfies Meta<typeof InstanceSwitcher>;
export default meta;
type Story = StoryObj<typeof meta>;

export const InDesktopApp: Story = {};
export const InBrowser: Story = { args: { names: ['team-a'], canManage: false } };
export const NoInstance: Story = { args: { current: null, names: [], canManage: false } };
