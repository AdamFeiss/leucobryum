<script setup lang="ts">
import InstanceSwitcher from '@/components/InstanceSwitcher.vue';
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
} from '@/components/ui/sidebar';
import { Toaster } from '@/components/ui/sonner';
import { manageInstances, openInstance, shell } from '@/lib/shell';
import { getTheme, nextTheme, setTheme, type Theme } from '@/theme';
import { Link, usePage } from '@inertiajs/vue3';
import { Inbox, LayoutDashboard, Monitor, Moon, Plug, Plus, ScrollText, Settings, Sparkles, Sun } from '@lucide/vue';
import { computed, ref } from 'vue';

const page = usePage<{ instance: string | null }>();
// Inside the desktop app the shell lists the instances. In a browser only this runner's own instance is known.
const info = shell();
const current = computed(() => info?.current ?? page.props.instance);
const names = computed(() => (info ? info.instances.map((i) => i.name) : current.value ? [current.value] : []));
const switchTo = (name: string) => {
    if (name !== current.value) {
        openInstance(name);
    }
};
const links = [
    { href: '/', label: 'Runs', icon: LayoutDashboard },
    { href: '/inbox', label: 'Inbox', icon: Inbox },
    { href: '/runs/new', label: 'New run', icon: Plus },
    { href: '/logs', label: 'Logs', icon: ScrollText },
    { href: '/connectors', label: 'Connectors', icon: Plug },
    { href: '/skills', label: 'Skills', icon: Sparkles },
    { href: '/settings', label: 'Settings', icon: Settings },
];
const theme = ref<Theme>(getTheme());
const cycle = () => {
    theme.value = nextTheme(theme.value);
    setTheme(theme.value);
};
const themeLabel = computed(() => theme.value.charAt(0).toUpperCase() + theme.value.slice(1));
const icon = computed(() => ({ dark: Moon, light: Sun, system: Monitor })[theme.value]);
const path = computed(() => page.url.split('?')[0]);
const active = (href: string) => (href === '/' ? path.value === '/' : path.value.startsWith(href));
</script>

<template>
    <SidebarProvider>
        <Sidebar collapsible="icon">
            <SidebarHeader>
                <InstanceSwitcher
                    :current="current"
                    :names="names"
                    :canManage="info !== null"
                    @switch="switchTo"
                    @manage="manageInstances"
                />
            </SidebarHeader>
            <SidebarContent>
                <SidebarGroup>
                    <SidebarGroupContent>
                        <SidebarMenu>
                            <SidebarMenuItem
                                v-for="link in links"
                                :key="link.href"
                            >
                                <SidebarMenuButton
                                    asChild
                                    :isActive="active(link.href)"
                                    :tooltip="link.label"
                                >
                                    <Link :href="link.href">
                                        <component :is="link.icon" />
                                        <span>{{ link.label }}</span>
                                    </Link>
                                </SidebarMenuButton>
                            </SidebarMenuItem>
                        </SidebarMenu>
                    </SidebarGroupContent>
                </SidebarGroup>
            </SidebarContent>
            <SidebarFooter>
                <SidebarMenu>
                    <SidebarMenuItem>
                        <SidebarMenuButton
                            :tooltip="`Theme: ${themeLabel}`"
                            @click="cycle"
                        >
                            <component :is="icon" />
                            <span>Theme: {{ themeLabel }}</span>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                </SidebarMenu>
            </SidebarFooter>
            <SidebarRail />
        </Sidebar>
        <SidebarInset>
            <header class="flex h-12 items-center gap-2 border-b px-4 md:hidden">
                <SidebarTrigger />
                <span class="font-semibold">Leucobryum</span>
            </header>
            <slot />
        </SidebarInset>
        <Toaster
            richColors
            closeButton
            position="bottom-right"
        />
    </SidebarProvider>
</template>
