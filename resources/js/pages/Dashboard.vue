<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { Card, CardContent } from '@aug/digisuite-ui-bundle/ui';
import { computed, onBeforeUnmount, onMounted } from 'vue';
import AppLayout from '../layouts/AppLayout.vue';
import StateBadge from '../components/StateBadge.vue';
import FilterBar from '../components/FilterBar.vue';
import type { Run } from '../types';

defineOptions({ layout: AppLayout });
const props = defineProps<{
    runs: Run[];
    pending: number;
    total: number;
    counts: Record<string, number>;
    filters: { q: string | null; state: string | null };
}>();

const states = computed(() =>
    [
        ['attention', 'Needs attention'],
        ['active', 'Active'],
        ['queued', 'Queued'],
        ['paused', 'Paused'],
        ['failed', 'Failed'],
        ['completed', 'Completed'],
        ['cancelled', 'Cancelled'],
    ].map(([value, label]) => ({ value, label: `${label} (${props.counts[value] ?? 0})` })),
);
const filtered = computed(() => props.filters.q || props.filters.state);

let timer: number | undefined;
onMounted(() => (timer = window.setInterval(() => router.reload({ only: ['runs', 'pending', 'counts', 'total', 'filters'] }), 3000)));
onBeforeUnmount(() => window.clearInterval(timer));

const needsYou = (run: Run) => run.state === 'waiting_input' || run.stalled;
</script>

<template>
    <main class="mx-auto max-w-5xl space-y-4 p-6">
        <Link v-if="pending > 0" href="/inbox" class="block rounded border p-3 text-sm underline">
            {{ pending }} ticket(s) waiting in the inbox
        </Link>

        <FilterBar
            :q="filters.q ?? ''"
            param="state"
            :value="filters.state ?? ''"
            :options="states"
            all-label="All states"
            placeholder="Search runs: ticket key, summary, prompt, branch"
            :summary="filtered ? `${runs.length} of ${total}` : undefined"
        />

        <p v-if="runs.length === 0 && filtered" class="text-muted-foreground text-sm">No run matches this filter.</p>
        <p v-else-if="runs.length === 0" class="text-muted-foreground text-sm">No runs yet. Approve a ticket in the inbox or start a new run.</p>

        <Card v-for="run in runs" :key="run.id" :class="needsYou(run) ? 'border-primary' : ''">
            <CardContent class="flex items-center justify-between gap-4 py-4">
                <div class="min-w-0">
                    <Link :href="`/runs/${run.id}`" class="font-medium underline">
                        {{ run.ticket?.jira_key ?? `Run #${run.id}` }}
                    </Link>
                    <p class="text-muted-foreground truncate text-sm">{{ run.ticket?.summary ?? run.prompt }}</p>
                </div>
                <div class="flex shrink-0 items-center gap-3 text-sm">
                    <span class="text-muted-foreground">${{ run.cost_usd.toFixed(2) }}</span>
                    <StateBadge :state="run.state" :stalled="run.stalled" />
                </div>
            </CardContent>
        </Card>
    </main>
</template>
