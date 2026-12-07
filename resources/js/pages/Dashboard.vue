<script setup lang="ts">
import BranchLink from '@/components/BranchLink.vue';
import FilterBar from '@/components/FilterBar.vue';
import SystemMonitor from '@/components/monitor/SystemMonitor.vue';
import StateBadge from '@/components/StateBadge.vue';
import { Card, CardContent } from '@/components/ui/card';
import AppLayout from '@/layouts/AppLayout.vue';
import { ago } from '@/lib/time';
import type { Run } from '@/types';
import { Link, router } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, onMounted } from 'vue';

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
onMounted(
    () =>
        (timer = window.setInterval(
            () => router.reload({ only: ['runs', 'pending', 'counts', 'total', 'filters'] }),
            3000,
        )),
);
onBeforeUnmount(() => window.clearInterval(timer));

const needsYou = (run: Run) => run.state === 'waiting_input' || run.stalled;
</script>

<template>
    <main class="mx-auto max-w-[1800px] p-6">
        <div class="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_26rem]">
            <section class="min-w-0 space-y-4">
                <Link
                    v-if="pending > 0"
                    href="/inbox"
                    class="block rounded border p-3 text-sm underline"
                >
                    {{ pending }} ticket(s) waiting in the inbox
                </Link>

                <FilterBar
                    :q="filters.q ?? ''"
                    param="state"
                    :value="filters.state ?? ''"
                    :options="states"
                    allLabel="All states"
                    placeholder="Search runs: ticket key, summary, prompt, branch"
                    :summary="filtered ? `${runs.length} of ${total}` : undefined"
                />

                <p
                    v-if="runs.length === 0 && filtered"
                    class="text-muted-foreground text-sm"
                >
                    No run matches this filter.
                </p>
                <p
                    v-else-if="runs.length === 0"
                    class="text-muted-foreground text-sm"
                >
                    No runs yet. Approve a ticket in the inbox or start a new run.
                </p>

                <div class="grid grid-cols-1 gap-3 md:grid-cols-2 2xl:grid-cols-3">
                    <Card
                        v-for="run in runs"
                        :key="run.id"
                        class="gap-0 py-0"
                        :class="needsYou(run) ? 'border-primary' : ''"
                    >
                        <CardContent class="flex h-full flex-col gap-2 p-3">
                            <div class="flex items-start justify-between gap-2">
                                <Link
                                    :href="`/runs/${run.id}`"
                                    class="font-medium underline"
                                >
                                    {{ run.ticket?.jira_key ?? `Run #${run.id}` }}
                                </Link>
                                <StateBadge
                                    :state="run.state"
                                    :stalled="run.stalled"
                                    :existing="run.existing"
                                    class="justify-end"
                                />
                            </div>
                            <p class="line-clamp-2 text-sm">{{ run.ticket?.summary ?? run.prompt }}</p>
                            <BranchLink
                                v-if="run.branch"
                                :runId="run.id"
                                :branch="run.branch"
                            />
                            <p class="text-muted-foreground mt-auto flex flex-wrap gap-x-3 text-xs">
                                <span>${{ run.cost_usd.toFixed(2) }}</span>
                                <span v-if="run.triage?.repo">{{ run.triage.repo }}</span>
                                <span v-if="run.last_event_at">{{ ago(run.last_event_at) }}</span>
                            </p>
                        </CardContent>
                    </Card>
                </div>
            </section>

            <aside class="xl:sticky xl:top-6">
                <SystemMonitor />
            </aside>
        </div>
    </main>
</template>
