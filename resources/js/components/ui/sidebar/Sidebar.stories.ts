import { Inbox, LayoutDashboard, Settings } from '@lucide/vue';
import type { Meta, StoryObj } from '@storybook/vue3-vite';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarGroup,
    SidebarGroupContent,
    SidebarHeader,
    SidebarInset,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
    SidebarProvider,
    SidebarRail,
    SidebarTrigger,
} from '.';

// The app's navigation, without Inertia: plain anchors stand in for `Link`.
const meta = {
    title: 'UI/Sidebar',
    component: Sidebar,
    parameters: { layout: 'fullscreen' },
    argTypes: { collapsible: { control: 'select', options: ['icon', 'offcanvas', 'none'] } },
    args: { collapsible: 'icon' },
    render: (args) => ({
        components: {
            Sidebar,
            SidebarContent,
            SidebarFooter,
            SidebarGroup,
            SidebarGroupContent,
            SidebarHeader,
            SidebarInset,
            SidebarMenu,
            SidebarMenuButton,
            SidebarMenuItem,
            SidebarProvider,
            SidebarRail,
            SidebarTrigger,
            LayoutDashboard,
            Inbox,
            Settings,
        },
        setup: () => ({ args }),
        template: `
            <SidebarProvider style="min-height: 24rem">
                <Sidebar v-bind="args" class="absolute">
                    <SidebarHeader><span class="px-2 font-semibold">Leucobryum</span></SidebarHeader>
                    <SidebarContent>
                        <SidebarGroup>
                            <SidebarGroupContent>
                                <SidebarMenu>
                                    <SidebarMenuItem>
                                        <SidebarMenuButton as-child is-active tooltip="Runs">
                                            <a href="#"><LayoutDashboard /><span>Runs</span></a>
                                        </SidebarMenuButton>
                                    </SidebarMenuItem>
                                    <SidebarMenuItem>
                                        <SidebarMenuButton as-child tooltip="Inbox">
                                            <a href="#"><Inbox /><span>Inbox</span></a>
                                        </SidebarMenuButton>
                                    </SidebarMenuItem>
                                    <SidebarMenuItem>
                                        <SidebarMenuButton as-child tooltip="Settings">
                                            <a href="#"><Settings /><span>Settings</span></a>
                                        </SidebarMenuButton>
                                    </SidebarMenuItem>
                                </SidebarMenu>
                            </SidebarGroupContent>
                        </SidebarGroup>
                    </SidebarContent>
                    <SidebarFooter><span class="px-2 text-xs">Footer</span></SidebarFooter>
                    <SidebarRail />
                </Sidebar>
                <SidebarInset>
                    <header class="flex h-12 items-center gap-2 border-b px-4"><SidebarTrigger />Page content</header>
                </SidebarInset>
            </SidebarProvider>`,
    }),
} satisfies Meta<typeof Sidebar>;
export default meta;
type Story = StoryObj<typeof meta>;

export const CollapsesToIcons: Story = {};
export const Offcanvas: Story = { args: { collapsible: 'offcanvas' } };
