<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { LoaderCircle, RefreshCw } from '@lucide/vue';
import { onBeforeUnmount, onMounted, ref } from 'vue';
import {
    addLocal,
    addRemote,
    checkRemote,
    inTauri,
    listInstances,
    openInstance,
    removeInstance,
    type Instance,
} from './tauri';

const instances = ref<Instance[]>([]);
// Remote instances only: undefined while the first check runs.
const online = ref<Record<string, boolean>>({});
const last = ref<string | null>(null);
// Whether a runner can start on this machine. Old shells do not say, and they could.
const localRuntime = ref(true);
const kind = ref<'local' | 'remote'>('local');
const name = ref('');
const root = ref('');
const address = ref('');
const error = ref('');
const busy = ref<string | null>(null);
const ready = ref(false);

async function refresh() {
    const overview = await listInstances();
    instances.value = overview.instances;
    last.value = overview.last;
    localRuntime.value = overview.local_runtime ?? true;
    if (!localRuntime.value) {
        kind.value = 'remote';
    }
    if (!root.value && overview.home) {
        root.value = `${overview.home}/jar`;
    }
    return overview;
}

const CHECK_WINDOW_MS = 5000;
const RETRY_DELAY_MS = 500;
let generation = 0;
let polling = false;

/** Retries for `windowMs`, so a runner that is just starting counts as online. A newer check cancels it. */
async function probe(name: string, windowMs: number, gen: number): Promise<boolean> {
    const deadline = Date.now() + windowMs;
    for (;;) {
        if (await checkRemote(name).catch(() => false)) {
            return true;
        }
        if (gen !== generation || Date.now() >= deadline) {
            return false;
        }
        await new Promise((resolve) => setTimeout(resolve, RETRY_DELAY_MS));
    }
}

async function checkRemotes(windowMs: number, settledOnly = false) {
    const gen = generation;
    await Promise.all(
        instances.value
            .filter((i) => i.kind === 'remote' && (!settledOnly || online.value[i.name] !== undefined))
            .map(async (i) => {
                const result = await probe(i.name, windowMs, gen);
                if (gen === generation) {
                    online.value[i.name] = result;
                }
            }),
    );
}

async function poll() {
    if (polling) {
        return;
    }
    polling = true;
    // An instance still in its first check window keeps its spinner.
    await checkRemotes(0, true);
    polling = false;
}

// F5 reloads the instance status, not the page: a real reload would reopen the last instance.
async function reload() {
    generation++;
    online.value = {};
    await refresh();
    await checkRemotes(CHECK_WINDOW_MS);
}
const onKey = (e: KeyboardEvent) => {
    if (e.key === 'F5') {
        e.preventDefault();
        void reload();
    }
};

let timer: number | undefined;
onBeforeUnmount(() => {
    window.clearInterval(timer);
    window.removeEventListener('keydown', onKey);
});

async function open(instance: string) {
    error.value = '';
    busy.value = instance;
    try {
        await openInstance(instance);
    } catch (e) {
        error.value = String(e);
        busy.value = null;
    }
}

async function add() {
    error.value = '';
    try {
        if (kind.value === 'remote') {
            await addRemote(name.value.trim(), address.value);
        } else {
            await addLocal(name.value.trim(), root.value);
        }
    } catch (e) {
        error.value = String(e);
        return;
    }
    await open(name.value.trim());
}

async function remove(instance: string) {
    await removeInstance(instance);
    await refresh();
}

const describe = (i: Instance) => (i.kind === 'local' ? `local · ${i.root} · port ${i.port}` : i.address);
const offline = (i: Instance) => i.kind === 'remote' && online.value[i.name] === false;
const checkingNow = (i: Instance) => i.kind === 'remote' && online.value[i.name] === undefined;
const unavailable = (i: Instance) => i.kind === 'local' && !localRuntime.value;
const unconfirmed = (i: Instance) => unavailable(i) || (i.kind === 'remote' && online.value[i.name] !== true);

onMounted(async () => {
    if (!inTauri()) {
        error.value = 'This page runs inside the desktop app.';
        ready.value = true;
        return;
    }
    const { instances: all, last: lastOpened, auto_open: autoOpen = true } = await refresh();
    const params = new URLSearchParams(location.search);
    const openable = (name: string | null) => all.some((i) => i.name === name && !unavailable(i));
    const requested = params.get('open');
    if (requested && openable(requested)) {
        return open(requested);
    }
    const choose = params.has('choose');
    if (autoOpen && !choose && lastOpened && openable(lastOpened)) {
        return open(lastOpened);
    }
    ready.value = true;
    window.addEventListener('keydown', onKey);
    void checkRemotes(CHECK_WINDOW_MS);
    timer = window.setInterval(poll, 5000);
});
</script>

<template>
    <main class="mx-auto flex min-h-screen max-w-xl flex-col justify-center gap-4 p-6">
        <div
            v-if="busy"
            class="text-muted-foreground flex items-center justify-center gap-3"
        >
            <LoaderCircle class="size-5 animate-spin" />
            <span>Opening {{ busy }}…</span>
        </div>
        <template v-else-if="ready">
            <h1 class="text-xl font-semibold">Leucobryum</h1>

            <Card v-if="instances.length">
                <CardHeader class="flex flex-row items-center justify-between">
                    <CardTitle>Instances</CardTitle>
                    <Button
                        size="icon"
                        variant="ghost"
                        title="Check the instances again (F5)"
                        aria-label="Refresh"
                        @click="reload"
                    >
                        <RefreshCw class="size-4" />
                    </Button>
                </CardHeader>
                <CardContent class="space-y-2">
                    <div
                        v-for="i in instances"
                        :key="i.name"
                        class="flex items-center gap-2 rounded-md border p-3"
                    >
                        <div class="min-w-0 flex-1">
                            <div class="font-medium">
                                {{ i.name }}
                                <span
                                    v-if="i.name === last"
                                    class="text-muted-foreground text-xs font-normal"
                                >
                                    last opened
                                </span>
                            </div>
                            <div class="text-muted-foreground truncate text-xs">
                                <span
                                    v-if="offline(i)"
                                    class="text-destructive font-medium"
                                >
                                    remote offline
                                </span>
                                <template v-else-if="i.kind === 'remote'">
                                    {{ online[i.name] ? 'remote' : 'remote · checking…' }}
                                </template>
                                <span
                                    v-if="unavailable(i)"
                                    class="text-destructive font-medium"
                                >
                                    local unavailable
                                </span>
                                <template v-if="i.kind === 'local'">
                                    <template v-if="unavailable(i)">·</template>
                                    {{ describe(i) }}
                                </template>
                                <template v-else>· {{ describe(i) }}</template>
                            </div>
                        </div>
                        <Button
                            size="sm"
                            :disabled="unconfirmed(i)"
                            @click="open(i.name)"
                        >
                            <LoaderCircle
                                v-if="checkingNow(i)"
                                class="size-4 animate-spin"
                            />
                            <template v-else>Open</template>
                        </Button>
                        <Button
                            size="sm"
                            variant="ghost"
                            @click="remove(i.name)"
                        >
                            Remove
                        </Button>
                    </div>
                </CardContent>
            </Card>

            <Card>
                <CardHeader><CardTitle>Add instance</CardTitle></CardHeader>
                <CardContent>
                    <form
                        class="space-y-4"
                        @submit.prevent="add"
                    >
                        <div class="flex gap-2">
                            <Button
                                v-if="localRuntime"
                                type="button"
                                :variant="kind === 'local' ? 'default' : 'outline'"
                                @click="kind = 'local'"
                            >
                                Run locally
                            </Button>
                            <Button
                                type="button"
                                :variant="kind === 'remote' ? 'default' : 'outline'"
                                @click="kind = 'remote'"
                            >
                                Connect to a remote runner
                            </Button>
                        </div>
                        <div class="space-y-1.5">
                            <Label for="name">Instance name</Label>
                            <Input
                                id="name"
                                v-model="name"
                                placeholder="team-a"
                                autocomplete="off"
                                required
                            />
                        </div>
                        <div
                            v-if="kind === 'local'"
                            class="space-y-1.5"
                        >
                            <Label for="root">Root directory</Label>
                            <Input
                                id="root"
                                v-model="root"
                                autocomplete="off"
                                required
                            />
                        </div>
                        <div
                            v-else
                            class="space-y-1.5"
                        >
                            <Label for="address">IP address (port optional)</Label>
                            <Input
                                id="address"
                                v-model="address"
                                placeholder="192.168.1.5:8000"
                                autocomplete="off"
                                required
                            />
                        </div>
                        <Button type="submit">Add and open</Button>
                    </form>
                </CardContent>
            </Card>

            <p
                v-if="error"
                class="text-destructive text-sm whitespace-pre-wrap"
            >
                {{ error }}
            </p>
        </template>
        <p
            v-else-if="error"
            class="text-destructive text-sm"
        >
            {{ error }}
        </p>
    </main>
</template>
