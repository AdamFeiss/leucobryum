<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Textarea } from '@/components/ui/textarea';
import AppLayout from '@/layouts/AppLayout.vue';
import type { Skill } from '@/types';
import { Link, router, useForm } from '@inertiajs/vue3';
import { computed, watch } from 'vue';

defineOptions({ layout: AppLayout });
const props = defineProps<{ skill: Skill; dir: string }>();

const form = useForm({ content: props.skill.content });
// After a save, the page shows what the file holds now.
watch(
    () => props.skill.content,
    (content) => form.defaults({ content }).reset(),
);
const changed = computed(() => form.content !== props.skill.content);

const destroy = () => {
    if (window.confirm(`Delete the skill "${props.skill.name}" and all its files from ${props.dir}?`)) {
        router.post(`/skills/${props.skill.name}/delete`);
    }
};
</script>

<template>
    <main class="mx-auto max-w-5xl space-y-4 p-6">
        <header class="flex items-center justify-between gap-3">
            <div>
                <h1 class="text-xl font-semibold">{{ skill.name }}</h1>
                <p class="text-muted-foreground text-sm">
                    <Link
                        href="/skills"
                        class="underline"
                    >
                        Skills
                    </Link>
                    ·
                    <span class="font-mono">{{ dir }}/{{ skill.name }}/SKILL.md</span>
                </p>
            </div>
            <Button
                variant="destructive"
                @click="destroy"
            >
                Delete
            </Button>
        </header>

        <Card>
            <CardHeader><CardTitle>SKILL.md</CardTitle></CardHeader>
            <CardContent>
                <form
                    class="space-y-3"
                    @submit.prevent="form.post(`/skills/${skill.name}`, { preserveScroll: true })"
                >
                    <Textarea
                        v-model="form.content"
                        rows="24"
                        class="font-mono text-xs"
                        spellcheck="false"
                        aria-label="SKILL.md"
                    />
                    <p
                        v-if="form.errors.content"
                        class="text-destructive text-sm"
                    >
                        {{ form.errors.content }}
                    </p>
                    <div class="flex items-center gap-3">
                        <Button
                            type="submit"
                            :disabled="form.processing || !changed"
                        >
                            Save
                        </Button>
                        <Button
                            v-if="changed"
                            type="button"
                            variant="ghost"
                            @click="form.reset()"
                        >
                            Discard changes
                        </Button>
                    </div>
                </form>
            </CardContent>
        </Card>

        <Card v-if="skill.files.length">
            <CardHeader><CardTitle>Other files</CardTitle></CardHeader>
            <CardContent>
                <ul class="text-muted-foreground space-y-1 font-mono text-xs">
                    <li
                        v-for="file in skill.files"
                        :key="file"
                    >
                        {{ file }}
                    </li>
                </ul>
                <p class="text-muted-foreground mt-3 text-xs">Edit these in your editor. This page manages SKILL.md.</p>
            </CardContent>
        </Card>
    </main>
</template>
