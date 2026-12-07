<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { Toaster, type ToasterProps } from 'vue-sonner';
import 'vue-sonner/style.css';

const props = defineProps<ToasterProps>();

// The app switches themes with a `dark` class on <html>. Sonner needs to know for the colors the tokens do not cover.
const appTheme = ref<'light' | 'dark'>('light');
const read = () => (appTheme.value = document.documentElement.classList.contains('dark') ? 'dark' : 'light');
const observer = new MutationObserver(read);
onMounted(() => {
    read();
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
});
onBeforeUnmount(() => observer.disconnect());
</script>

<template>
    <!-- Sonner sets its colors per theme with selectors that beat a plain class, so the token overrides are important. -->
    <Toaster
        class="toaster group font-[inherit]! [--border-radius:var(--radius)]! [--error-bg:color-mix(in_oklch,var(--destructive)_12%,var(--popover))]! [--error-border:color-mix(in_oklch,var(--destructive)_40%,var(--border))]! [--error-text:var(--destructive)]! [--normal-bg:var(--popover)]! [--normal-border:var(--border)]! [--normal-text:var(--popover-foreground)]!"
        v-bind="props"
        :theme="props.theme ?? appTheme"
    />
</template>
