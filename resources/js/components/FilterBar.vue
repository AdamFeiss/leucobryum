<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { router } from '@inertiajs/vue3';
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

// The select cannot hold an empty value, so "all" stands for no filter.
const ALL = '__all__';

const text = ref(props.q);
const choice = ref(props.value || ALL);
let timer: number | undefined;

const go = () =>
    router.get(
        window.location.pathname,
        { q: text.value.trim() || undefined, [props.param]: choice.value === ALL ? undefined : choice.value },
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
    choice.value = ALL;
};
const active = () => text.value.trim() !== '' || choice.value !== ALL;
</script>

<template>
    <div class="flex flex-wrap items-center gap-2">
        <Input
            v-model="text"
            type="search"
            :placeholder="placeholder"
            class="min-w-64 flex-1"
            aria-label="Search"
        />
        <Select v-model="choice">
            <SelectTrigger
                class="w-52"
                :aria-label="allLabel"
            >
                <SelectValue :placeholder="allLabel" />
            </SelectTrigger>
            <SelectContent>
                <SelectItem :value="ALL">{{ allLabel }}</SelectItem>
                <SelectItem
                    v-for="option in options"
                    :key="option.value"
                    :value="option.value"
                >
                    {{ option.label }}
                </SelectItem>
            </SelectContent>
        </Select>
        <Button
            v-if="active()"
            variant="ghost"
            size="sm"
            @click="clear"
        >
            Clear
        </Button>
        <span
            v-if="summary"
            class="text-muted-foreground text-sm"
        >
            {{ summary }}
        </span>
    </div>
</template>
