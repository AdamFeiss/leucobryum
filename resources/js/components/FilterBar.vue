<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { Button } from '@aug/digisuite-ui-bundle/ui';
import { onBeforeUnmount, ref, watch } from 'vue';

export interface Option {
    value: string;
    label: string;
}

const props = defineProps<{
    q: string;
    /** Query parameter of the dropdown, e.g. `state`. */
    param: string;
    value: string;
    options: Option[];
    allLabel: string;
    placeholder: string;
    /** Shown after the controls, e.g. "3 of 45". */
    summary?: string;
}>();

const text = ref(props.q);
const choice = ref(props.value);
let timer: number | undefined;

const go = () =>
    router.get(
        window.location.pathname,
        { q: text.value.trim() || undefined, [props.param]: choice.value || undefined },
        { preserveState: true, preserveScroll: true, replace: true },
    );

watch(text, () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(go, 250);
});
watch(choice, go);
onBeforeUnmount(() => window.clearTimeout(timer));

const clear = () => {
    text.value = '';
    choice.value = '';
};
const active = () => text.value.trim() !== '' || choice.value !== '';
</script>

<template>
    <div class="flex flex-wrap items-center gap-2">
        <input
            v-model="text"
            type="search"
            :placeholder="placeholder"
            class="min-w-64 flex-1 rounded border p-2 text-sm"
            aria-label="Search"
        />
        <select v-model="choice" class="rounded border p-2 text-sm" :aria-label="allLabel">
            <option value="">{{ allLabel }}</option>
            <option v-for="option in options" :key="option.value" :value="option.value">{{ option.label }}</option>
        </select>
        <Button v-if="active()" variant="ghost" size="sm" @click="clear">Clear</Button>
        <span v-if="summary" class="text-muted-foreground text-sm">{{ summary }}</span>
    </div>
</template>
