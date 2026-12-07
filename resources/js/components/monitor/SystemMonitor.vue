<script setup lang="ts">
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { duration } from '@/lib/time';
import { Link } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import AsciiGraph from './AsciiGraph.vue';
import Meter from './Meter.vue';

interface Process {
    pid: number;
    name: string;
    cmd: string;
    kind: 'runner' | 'agent' | 'system';
    run_id: number | null;
    cpu: number;
    mem_mb: number;
    threads: number;
}
interface Snapshot {
    cpu: number;
    cores: number[];
    memory: { total_mb: number; used_mb: number; swap_total_mb: number; swap_used_mb: number };
    load: [number, number, number];
    uptime_seconds: number;
    processes: Process[];
}

const HISTORY = 60;
const snapshot = ref<Snapshot | null>(null);
const cpuHistory = ref<number[]>([]);
const memHistory = ref<number[]>([]);
const failed = ref(false);

const percent = (used: number, total: number) => (total ? (used / total) * 100 : 0);
const gb = (mb: number) => (mb / 1024).toFixed(1);

async function poll() {
    try {
        const response = await fetch('/api/monitor', { headers: { Accept: 'application/json' } });
        if (!response.ok) {
            throw new Error(String(response.status));
        }
        const data: Snapshot = await response.json();
        snapshot.value = data;
        cpuHistory.value = [...cpuHistory.value, data.cpu].slice(-HISTORY);
        memHistory.value = [...memHistory.value, percent(data.memory.used_mb, data.memory.total_mb)].slice(-HISTORY);
        failed.value = false;
    } catch {
        failed.value = true;
    }
}

let timer: number | undefined;
onMounted(() => {
    void poll();
    timer = window.setInterval(poll, 2000);
});
onBeforeUnmount(() => window.clearInterval(timer));

const memory = computed(() => snapshot.value?.memory);
const kindClass: Record<string, string> = {
    runner: 'text-sky-600 dark:text-sky-400',
    agent: 'text-emerald-600 dark:text-emerald-400',
    system: 'text-muted-foreground',
};
</script>

<template>
    <Card>
        <CardHeader class="pb-2">
            <CardTitle class="flex items-baseline justify-between text-base">
                <span>System</span>
                <span
                    v-if="snapshot"
                    class="text-muted-foreground font-mono text-xs font-normal"
                >
                    load {{ snapshot.load.map((l) => l.toFixed(2)).join(' ') }} · up
                    {{ duration(snapshot.uptime_seconds) }}
                </span>
            </CardTitle>
        </CardHeader>
        <CardContent class="space-y-4">
            <p
                v-if="failed && !snapshot"
                class="text-muted-foreground text-sm"
            >
                The monitor is not available.
            </p>

            <template v-if="snapshot">
                <section class="space-y-1">
                    <div class="flex justify-between font-mono text-xs">
                        <span class="text-muted-foreground">CPU</span>
                        <span>{{ snapshot.cpu.toFixed(0) }}%</span>
                    </div>
                    <AsciiGraph
                        :values="cpuHistory"
                        :rows="4"
                        :width="HISTORY"
                        class="overflow-hidden text-[10px]"
                    />
                </section>

                <section class="grid grid-cols-1 gap-x-4 gap-y-0.5 sm:grid-cols-2 xl:grid-cols-1 2xl:grid-cols-2">
                    <Meter
                        v-for="(core, i) in snapshot.cores"
                        :key="i"
                        :label="`C${i}`"
                        :percent="core"
                        :width="10"
                    />
                </section>

                <section class="space-y-1">
                    <div class="flex justify-between font-mono text-xs">
                        <span class="text-muted-foreground">MEM</span>
                        <span v-if="memory">{{ gb(memory.used_mb) }} / {{ gb(memory.total_mb) }} GB</span>
                    </div>
                    <AsciiGraph
                        :values="memHistory"
                        :rows="2"
                        :width="HISTORY"
                        class="overflow-hidden text-[10px]"
                    />
                    <Meter
                        v-if="memory && memory.swap_total_mb"
                        label="SWP"
                        :percent="percent(memory.swap_used_mb, memory.swap_total_mb)"
                        :detail="`${gb(memory.swap_used_mb)} / ${gb(memory.swap_total_mb)} GB`"
                        :width="10"
                    />
                </section>

                <section>
                    <table class="w-full font-mono text-xs">
                        <thead class="text-muted-foreground text-left">
                            <tr>
                                <th class="pr-2 font-normal">PID</th>
                                <th class="pr-2 font-normal">NAME</th>
                                <th class="pr-2 text-right font-normal">CPU%</th>
                                <th class="text-right font-normal">MEM</th>
                            </tr>
                        </thead>
                        <tbody>
                            <tr
                                v-for="process in snapshot.processes"
                                :key="process.pid"
                                :title="process.cmd"
                            >
                                <td class="text-muted-foreground pr-2">{{ process.pid }}</td>
                                <td
                                    class="max-w-0 truncate pr-2"
                                    :class="kindClass[process.kind]"
                                >
                                    <Link
                                        v-if="process.run_id"
                                        :href="`/runs/${process.run_id}`"
                                        class="underline"
                                    >
                                        #{{ process.run_id }}
                                    </Link>
                                    {{ process.name }}
                                </td>
                                <td class="pr-2 text-right">{{ process.cpu.toFixed(1) }}</td>
                                <td class="text-right">{{ process.mem_mb.toFixed(0) }}M</td>
                            </tr>
                        </tbody>
                    </table>
                </section>
            </template>
        </CardContent>
    </Card>
</template>
