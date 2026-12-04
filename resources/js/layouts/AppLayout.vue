<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

const page = usePage();
const links = [
    { href: '/', label: 'Runs' },
    { href: '/inbox', label: 'Inbox' },
    { href: '/runs/new', label: 'New run' },
    { href: '/settings', label: 'Settings' },
];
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
            </div>
        </nav>
        <slot />
    </div>
</template>
