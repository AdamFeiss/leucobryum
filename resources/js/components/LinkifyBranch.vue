<script setup lang="ts">
import BranchLink from '@/components/BranchLink.vue';
import { useLinkify } from '@/lib/linkify';
import { ref, watch } from 'vue';

const props = defineProps<{ runId: number; branch: string | null }>();
const root = ref<HTMLElement | null>(null);

const { rescan } = useLinkify(root, () =>
    props.branch
        ? [{ text: props.branch, component: BranchLink, props: { runId: props.runId, branch: props.branch } }]
        : [],
);

watch(() => [props.runId, props.branch], rescan);
</script>

<template>
    <div ref="root"><slot /></div>
</template>
