<script setup lang="ts">
import { Card } from '@aug/digisuite-ui-bundle/ui';

defineProps<{ appName: string }>();
</script>

<template>
    <main class="mx-auto max-w-5xl p-6">
        <Card class="p-6">
            <h1 class="text-xl font-semibold">{{ appName }}</h1>
            <p class="text-muted-foreground text-sm">No agent runs yet.</p>
        </Card>
    </main>
</template>
