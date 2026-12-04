<script setup lang="ts">
defineProps<{ error: { status: number; message: string } }>();
</script>

<template>
    <div class="flex min-h-screen items-center justify-center px-6">
        <main class="flex items-center gap-4">
            <span class="border-r pr-4 text-lg font-medium">{{ error.status }}</span>
            <p class="text-sm">{{ error.message }}</p>
        </main>
    </div>
</template>
