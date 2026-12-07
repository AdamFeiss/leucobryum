<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import AppLayout from '@/layouts/AppLayout.vue';
import { router } from '@inertiajs/vue3';
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';

interface Entry {
    ts: number;
    source: string;
    level: string;
    target: string;
    text: string;
}

defineOptions({ layout: AppLayout });
const props = defineProps<{
    lines: Entry[];
    sources: string[];
    counts: Record<string, number>;
    filters: { q: string | null; source: string | null; level: string };
}>();

const ALL = '__all__';
const text = ref(props.filters.q ?? '');
const source = ref(props.filters.source ?? ALL);
const level = ref(props.filters.level);
const levels = [
    ['debug', 'Debug and above'],
    ['info', 'Info and above'],
    ['warn', 'Warnings and errors'],
    ['error', 'Errors only'],
];
const follow = ref(true);
const box = ref<HTMLElement | null>(null);

const go = () =>
    router.get(
        '/logs',
        {
            q: text.value.trim() || undefined,
            source: source.value === ALL ? undefined : source.value,
            level: level.value === 'info' ? undefined : level.value,
        },
        { preserveState: true, preserveScroll: true, replace: true },
    );
let debounce: number | undefined;
watch(text, () => {
    window.clearTimeout(debounce);
    debounce = window.setTimeout(go, 250);
});
watch([source, level], go);

let timer: number | undefined;
onMounted(() => {
    timer = window.setInterval(() => follow.value && router.reload({ only: ['lines', 'sources', 'counts'] }), 2000);
    scroll();
});
onBeforeUnmount(() => {
    window.clearInterval(timer);
    window.clearTimeout(debounce);
});

const scroll = () => nextTick(() => box.value && (box.value.scrollTop = box.value.scrollHeight));
watch(
    () => props.lines,
    () => follow.value && scroll(),
);
watch(follow, (on) => on && scroll());

const time = (ts: number) => new Date(ts).toLocaleTimeString([], { hour12: false });
const colors: Record<string, string> = {
    web: 'text-sky-600 dark:text-sky-400',
    schedule: 'text-amber-600 dark:text-amber-400',
    agents: 'text-emerald-600 dark:text-emerald-400',
    jar: 'text-muted-foreground',
};
const color = (name: string) => colors[name] ?? 'text-muted-foreground';
const levelClass: Record<string, string> = {
    trace: 'text-muted-foreground',
    debug: 'text-muted-foreground',
    info: 'text-sky-600 dark:text-sky-400',
    warn: 'text-amber-600 dark:text-amber-400 font-semibold',
    error: 'text-destructive font-semibold',
};
const rowClass = (entry: Entry) =>
    entry.level === 'error' ? 'bg-destructive/10' : entry.level === 'warn' ? 'bg-amber-500/10' : '';
const shortTarget = (target: string) => target.replace(/^app::/, '').replace(/^laravel::/, '');
const empty = computed(() => props.lines.length === 0);
</script>

<template>
    <main class="mx-auto max-w-screen-2xl space-y-4 p-6">
        <header class="flex flex-wrap items-center gap-2">
            <h1 class="mr-2 text-xl font-semibold">Logs</h1>
            <Input
                v-model="text"
                type="search"
                placeholder="Search the output"
                class="min-w-64 flex-1"
                aria-label="Search"
            />
            <Select v-model="source">
                <SelectTrigger
                    class="w-44"
                    aria-label="Source"
                >
                    <SelectValue placeholder="All sources" />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem :value="ALL">All sources</SelectItem>
                    <SelectItem
                        v-for="name in sources"
                        :key="name"
                        :value="name"
                    >
                        {{ name }}
                    </SelectItem>
                </SelectContent>
            </Select>
            <Select v-model="level">
                <SelectTrigger
                    class="w-48"
                    aria-label="Level"
                >
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem
                        v-for="[value, label] in levels"
                        :key="value"
                        :value="value"
                    >
                        {{ label }}
                    </SelectItem>
                </SelectContent>
            </Select>
            <Button
                :variant="follow ? 'default' : 'outline'"
                size="sm"
                @click="follow = !follow"
            >
                {{ follow ? 'Following' : 'Paused' }}
            </Button>
        </header>

        <p class="text-muted-foreground text-xs">
            <span
                v-for="name in ['error', 'warn', 'info', 'debug']"
                :key="name"
                class="mr-3"
            >
                {{ counts[name] ?? 0 }} {{ name }}
            </span>
        </p>

        <Card>
            <CardContent class="p-0">
                <div
                    ref="box"
                    class="max-h-[70vh] min-h-48 overflow-auto p-3 font-mono text-xs leading-5"
                >
                    <p
                        v-if="empty"
                        class="text-muted-foreground font-sans text-sm"
                    >
                        No output yet.
                        <code>jar:start</code>
                        collects the output of the web server, the scheduler and the supervisor here.
                    </p>
                    <div
                        v-for="(line, i) in lines"
                        :key="i"
                        class="flex gap-2 whitespace-pre-wrap rounded px-1"
                        :class="rowClass(line)"
                    >
                        <span class="text-muted-foreground shrink-0">{{ time(line.ts) }}</span>
                        <span
                            class="w-12 shrink-0 uppercase"
                            :class="levelClass[line.level]"
                        >
                            {{ line.level }}
                        </span>
                        <span
                            class="w-16 shrink-0"
                            :class="color(line.source)"
                        >
                            {{ line.source }}
                        </span>
                        <span class="min-w-0 break-all">
                            {{ line.text }}
                            <span
                                v-if="line.target"
                                class="text-muted-foreground"
                            >
                                · {{ shortTarget(line.target) }}
                            </span>
                        </span>
                    </div>
                </div>
            </CardContent>
        </Card>
    </main>
</template>
