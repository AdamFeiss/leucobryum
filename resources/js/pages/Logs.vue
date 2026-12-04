<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import AppLayout from '@/layouts/AppLayout.vue';

interface Entry {
    ts: number;
    source: string;
    text: string;
}

defineOptions({ layout: AppLayout });
const props = defineProps<{
    lines: Entry[];
    sources: string[];
    filters: { q: string | null; source: string | null };
}>();

const ALL = '__all__';
const text = ref(props.filters.q ?? '');
const source = ref(props.filters.source ?? ALL);
const follow = ref(true);
const box = ref<HTMLElement | null>(null);

const go = () =>
    router.get(
        '/logs',
        { q: text.value.trim() || undefined, source: source.value === ALL ? undefined : source.value },
        { preserveState: true, preserveScroll: true, replace: true },
    );
let debounce: number | undefined;
watch(text, () => {
    window.clearTimeout(debounce);
    debounce = window.setTimeout(go, 250);
});
watch(source, go);

let timer: number | undefined;
onMounted(() => {
    timer = window.setInterval(() => follow.value && router.reload({ only: ['lines', 'sources'] }), 2000);
    scroll();
});
onBeforeUnmount(() => {
    window.clearInterval(timer);
    window.clearTimeout(debounce);
});

const scroll = () => nextTick(() => box.value && (box.value.scrollTop = box.value.scrollHeight));
watch(() => props.lines, () => follow.value && scroll());
watch(follow, (on) => on && scroll());

const time = (ts: number) => new Date(ts).toLocaleTimeString([], { hour12: false });
const colors: Record<string, string> = {
    web: 'text-sky-600 dark:text-sky-400',
    schedule: 'text-amber-600 dark:text-amber-400',
    agents: 'text-emerald-600 dark:text-emerald-400',
    jar: 'text-muted-foreground',
};
const color = (name: string) => colors[name] ?? 'text-muted-foreground';
const problem = (line: Entry) => /\b(error|panic|failed|exited)\b/i.test(line.text);
const empty = computed(() => props.lines.length === 0);
</script>

<template>
    <main class="mx-auto max-w-6xl space-y-4 p-6">
        <header class="flex flex-wrap items-center gap-2">
            <h1 class="mr-2 text-xl font-semibold">Logs</h1>
            <Input v-model="text" type="search" placeholder="Search the output" class="min-w-64 flex-1" aria-label="Search" />
            <Select v-model="source">
                <SelectTrigger class="w-44" aria-label="Source"><SelectValue placeholder="All sources" /></SelectTrigger>
                <SelectContent>
                    <SelectItem :value="ALL">All sources</SelectItem>
                    <SelectItem v-for="name in sources" :key="name" :value="name">{{ name }}</SelectItem>
                </SelectContent>
            </Select>
            <Button :variant="follow ? 'default' : 'outline'" size="sm" @click="follow = !follow">
                {{ follow ? 'Following' : 'Paused' }}
            </Button>
        </header>

        <Card>
            <CardContent class="p-0">
                <div ref="box" class="max-h-[70vh] min-h-48 overflow-auto p-3 font-mono text-xs leading-5">
                    <p v-if="empty" class="text-muted-foreground font-sans text-sm">
                        No output yet. <code>jar:start</code> collects the output of the web server, the scheduler and the
                        supervisor here.
                    </p>
                    <div v-for="(line, i) in lines" :key="i" class="flex gap-2 whitespace-pre-wrap">
                        <span class="text-muted-foreground shrink-0">{{ time(line.ts) }}</span>
                        <span class="w-16 shrink-0" :class="color(line.source)">{{ line.source }}</span>
                        <span :class="problem(line) ? 'text-destructive' : ''" class="min-w-0 break-all">{{ line.text }}</span>
                    </div>
                </div>
            </CardContent>
        </Card>
    </main>
</template>
