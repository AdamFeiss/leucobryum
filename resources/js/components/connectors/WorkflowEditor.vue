<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import type { Catalog, ConnectorKind, WorkflowStep } from '@/types';
import { router, useForm } from '@inertiajs/vue3';
import { ArrowDown, ArrowUp, Plus, Trash2 } from '@lucide/vue';
import { watch } from 'vue';

const props = defineProps<{
    kind: string;
    definition: ConnectorKind;
    events: Catalog['events'];
    steps: WorkflowStep[];
}>();

const copy = () => props.steps.map((s) => ({ ...s, params: { ...s.params } }));
const form = useForm({ steps: copy() });

// What the server saved (or the preset it restored) replaces what is in the editor.
watch(
    () => props.steps,
    () => form.defaults({ steps: copy() }).reset(),
);

const actionOf = (step: WorkflowStep) => props.definition.actions.find((a) => a.id === step.action);

function add() {
    form.steps.push({
        id: `step-${Date.now()}`,
        event: props.events[props.events.length - 1].id,
        action: props.definition.actions[0].id,
        enabled: true,
        params: {},
    });
}

function move(index: number, by: -1 | 1) {
    const to = index + by;
    if (to < 0 || to >= form.steps.length) {
        return;
    }
    form.steps.splice(to, 0, ...form.steps.splice(index, 1));
}

const reset = () => router.post(`/connectors/${props.kind}/workflow/reset`, {}, { preserveScroll: true });
</script>

<template>
    <form
        class="space-y-3"
        @submit.prevent="form.post(`/connectors/${kind}/workflow`, { preserveScroll: true })"
    >
        <p
            v-if="!form.steps.length"
            class="text-muted-foreground text-sm"
        >
            No steps. The runner does nothing with this connector.
        </p>
        <div
            v-for="(step, index) in form.steps"
            :key="step.id"
            class="space-y-3 rounded-lg border p-3"
            :class="step.enabled ? '' : 'opacity-60'"
        >
            <div class="flex items-end gap-3">
                <div class="flex items-center gap-2 pb-2">
                    <Checkbox
                        :id="`${kind}-${step.id}-on`"
                        v-model="step.enabled"
                    />
                    <Label :for="`${kind}-${step.id}-on`">On</Label>
                </div>
                <div class="min-w-0 flex-1 space-y-1.5">
                    <Label>When</Label>
                    <Select v-model="step.event">
                        <SelectTrigger class="w-full"><SelectValue /></SelectTrigger>
                        <SelectContent>
                            <SelectItem
                                v-for="event in events"
                                :key="event.id"
                                :value="event.id"
                            >
                                {{ event.label }}
                            </SelectItem>
                        </SelectContent>
                    </Select>
                </div>
                <div class="min-w-0 flex-1 space-y-1.5">
                    <Label>Then</Label>
                    <Select
                        v-model="step.action"
                        @update:modelValue="step.params = {}"
                    >
                        <SelectTrigger class="w-full"><SelectValue /></SelectTrigger>
                        <SelectContent>
                            <SelectItem
                                v-for="action in definition.actions"
                                :key="action.id"
                                :value="action.id"
                            >
                                {{ action.label }}
                            </SelectItem>
                        </SelectContent>
                    </Select>
                </div>
                <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    title="Move up"
                    :disabled="index === 0"
                    @click="move(index, -1)"
                >
                    <ArrowUp />
                </Button>
                <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    title="Move down"
                    :disabled="index === form.steps.length - 1"
                    @click="move(index, 1)"
                >
                    <ArrowDown />
                </Button>
                <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    title="Remove step"
                    @click="form.steps.splice(index, 1)"
                >
                    <Trash2 />
                </Button>
            </div>
            <div
                v-if="actionOf(step)?.params.length"
                class="grid grid-cols-2 gap-3"
            >
                <template
                    v-for="param in actionOf(step)?.params"
                    :key="param.key"
                >
                    <div
                        v-if="param.type === 'bool'"
                        class="col-span-2 flex items-center gap-2"
                    >
                        <Checkbox
                            :id="`${kind}-${step.id}-${param.key}`"
                            :modelValue="step.params[param.key] === true"
                            @update:modelValue="step.params[param.key] = $event === true"
                        />
                        <Label :for="`${kind}-${step.id}-${param.key}`">{{ param.label }}</Label>
                    </div>
                    <div
                        v-else
                        class="space-y-1.5"
                    >
                        <Label :for="`${kind}-${step.id}-${param.key}`">{{ param.label }}</Label>
                        <Input
                            :id="`${kind}-${step.id}-${param.key}`"
                            :modelValue="String(step.params[param.key] ?? '')"
                            :placeholder="param.placeholder"
                            @update:modelValue="step.params[param.key] = String($event)"
                        />
                    </div>
                </template>
            </div>
        </div>
        <p
            v-if="form.errors.steps"
            class="text-destructive text-sm"
        >
            {{ form.errors.steps }}
        </p>
        <div class="flex flex-wrap items-center gap-2">
            <Button
                type="button"
                variant="outline"
                @click="add"
            >
                <Plus />
                Add step
            </Button>
            <Button
                type="submit"
                :disabled="form.processing"
            >
                Save workflow
            </Button>
            <Button
                type="button"
                variant="ghost"
                @click="reset"
            >
                Reset to preset
            </Button>
            <span
                v-if="form.recentlySuccessful"
                class="text-sm"
            >
                Saved.
            </span>
        </div>
    </form>
</template>
