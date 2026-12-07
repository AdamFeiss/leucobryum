<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { ConnectorKind, ConnectorState } from '@/types';
import { useForm } from '@inertiajs/vue3';
import { watch } from 'vue';

const props = defineProps<{ kind: string; definition: ConnectorKind; connector: ConnectorState }>();

const values = () => ({ enabled: props.connector.enabled, config: { ...props.connector.config } });
const form = useForm(values());

// The server trims what it saves; show what it kept.
watch(
    () => props.connector,
    () => form.defaults(values()).reset(),
);
</script>

<template>
    <form
        class="space-y-4"
        @submit.prevent="form.post(`/connectors/${kind}/settings`, { preserveScroll: true })"
    >
        <div class="flex items-center gap-3">
            <Checkbox
                :id="`${kind}-enabled`"
                v-model="form.enabled"
            />
            <Label :for="`${kind}-enabled`">Enabled</Label>
        </div>
        <div class="grid grid-cols-2 gap-3">
            <div
                v-for="field in definition.config"
                :key="field.key"
                class="space-y-1.5"
                :class="field.wide ? 'col-span-2' : ''"
            >
                <Label :for="`${kind}-${field.key}`">{{ field.label }}</Label>
                <Input
                    :id="`${kind}-${field.key}`"
                    v-model="form.config[field.key]"
                    :placeholder="field.placeholder"
                />
            </div>
        </div>
        <Button
            type="submit"
            :disabled="form.processing"
        >
            Save settings
        </Button>
        <span
            v-if="form.recentlySuccessful"
            class="ml-2 text-sm"
        >
            Saved.
        </span>
    </form>
</template>
