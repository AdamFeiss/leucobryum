<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { LoaderCircle } from '@lucide/vue';
import { onMounted, ref } from 'vue';
import { addLocal, addRemote, inTauri, listInstances, openInstance, removeInstance, type Instance } from './tauri';

const instances = ref<Instance[]>([]);
const last = ref<string | null>(null);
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
    if (!root.value && overview.home) {
        root.value = `${overview.home}/jar`;
    }
    return overview;
}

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

const describe = (i: Instance) => (i.kind === 'local' ? `local · ${i.root} · port ${i.port}` : `remote · ${i.address}`);

onMounted(async () => {
    if (!inTauri()) {
        error.value = 'This page runs inside the desktop app.';
        ready.value = true;
        return;
    }
    const { instances: all, last: lastOpened } = await refresh();
    const params = new URLSearchParams(location.search);
    const requested = params.get('open');
    if (requested && all.some((i) => i.name === requested)) {
        return open(requested);
    }
    const choose = params.has('choose');
    if (!choose && lastOpened && all.some((i) => i.name === lastOpened)) {
        return open(lastOpened);
    }
    ready.value = true;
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
                <CardHeader><CardTitle>Instances</CardTitle></CardHeader>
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
                            <div class="text-muted-foreground truncate text-xs">{{ describe(i) }}</div>
                        </div>
                        <Button
                            size="sm"
                            @click="open(i.name)"
                        >
                            Open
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
