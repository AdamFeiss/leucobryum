<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { getTheme, nextTheme, setTheme, type Theme } from '@/theme';
import { Link, usePage } from '@inertiajs/vue3';
import { Monitor, Moon, Sun } from '@lucide/vue';
import { computed, ref } from 'vue';

const page = usePage();
const links = [
    { href: '/', label: 'Runs' },
    { href: '/inbox', label: 'Inbox' },
    { href: '/runs/new', label: 'New run' },
    { href: '/logs', label: 'Logs' },
    { href: '/settings', label: 'Settings' },
];
const theme = ref<Theme>(getTheme());
const cycle = () => {
    theme.value = nextTheme(theme.value);
    setTheme(theme.value);
};
const icon = computed(() => ({ dark: Moon, light: Sun, system: Monitor })[theme.value]);
const path = computed(() => page.url.split('?')[0]);
const active = (href: string) => (href === '/' ? path.value === '/' : path.value.startsWith(href));
</script>

<template>
    <div class="min-h-screen">
        <nav class="border-b">
            <div class="mx-auto flex max-w-screen-2xl items-center gap-6 px-6 py-3">
                <span class="font-semibold">Leucobryum</span>
                <Link
                    v-for="link in links"
                    :key="link.href"
                    :href="link.href"
                    class="text-sm"
                    :class="active(link.href) ? 'font-semibold underline' : 'text-muted-foreground'"
                >
                    {{ link.label }}
                </Link>
                <Button
                    variant="ghost"
                    size="icon"
                    class="ml-auto"
                    :title="`Theme: ${theme}`"
                    @click="cycle"
                >
                    <component :is="icon" />
                </Button>
            </div>
        </nav>
        <slot />
    </div>
</template>
