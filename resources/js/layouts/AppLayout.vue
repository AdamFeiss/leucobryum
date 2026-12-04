<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import { Button } from '@aug/digisuite-ui-bundle/ui';
import { getTheme, nextTheme, setTheme, type Theme } from '../theme';

const page = usePage();
const links = [
    { href: '/', label: 'Runs' },
    { href: '/inbox', label: 'Inbox' },
    { href: '/runs/new', label: 'New run' },
    { href: '/settings', label: 'Settings' },
];
const theme = ref<Theme>(getTheme());
const cycle = () => {
    theme.value = nextTheme(theme.value);
    setTheme(theme.value);
};
const path = computed(() => page.url.split('?')[0]);
const active = (href: string) => (href === '/' ? path.value === '/' : path.value.startsWith(href));
</script>

<template>
    <div class="min-h-screen">
        <nav class="border-b">
            <div class="mx-auto flex max-w-5xl items-center gap-6 px-6 py-3">
                <span class="font-semibold">Jira Agent Runner</span>
                <Link
                    v-for="link in links"
                    :key="link.href"
                    :href="link.href"
                    class="text-sm"
                    :class="active(link.href) ? 'font-semibold underline' : 'text-muted-foreground'"
                >
                    {{ link.label }}
                </Link>
                <Button variant="ghost" size="sm" class="ml-auto" title="Theme: system, light, dark" @click="cycle">
                    {{ theme === 'dark' ? '🌙 Dark' : theme === 'light' ? '☀️ Light' : '🖥 System' }}
                </Button>
            </div>
        </nav>
        <slot />
    </div>
</template>
