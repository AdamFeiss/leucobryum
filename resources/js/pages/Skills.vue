<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AppLayout from '@/layouts/AppLayout.vue';
import type { SkillSummary } from '@/types';
import { Link, useForm } from '@inertiajs/vue3';

defineOptions({ layout: AppLayout });
defineProps<{ skills: SkillSummary[]; dir: string }>();

const form = useForm({ name: '', description: '' });
</script>

<template>
    <main class="mx-auto max-w-5xl space-y-4 p-6">
        <header>
            <h1 class="text-xl font-semibold">Skills</h1>
            <p class="text-muted-foreground text-sm">
                Your Claude skills in
                <span class="font-mono">{{ dir }}</span>
                . Changes apply to every Claude Code session on this machine.
            </p>
        </header>

        <p
            v-if="skills.length === 0"
            class="text-muted-foreground text-sm"
        >
            No skills yet.
        </p>
        <div class="grid grid-cols-1 gap-4 md:grid-cols-2">
            <Card
                v-for="skill in skills"
                :key="skill.name"
            >
                <CardHeader>
                    <CardTitle>
                        <Link
                            :href="`/skills/${skill.name}`"
                            class="underline"
                        >
                            {{ skill.name }}
                        </Link>
                    </CardTitle>
                    <CardDescription class="line-clamp-3">{{ skill.description || 'No description' }}</CardDescription>
                </CardHeader>
                <CardContent
                    v-if="skill.files"
                    class="text-muted-foreground text-xs"
                >
                    {{ skill.files }} more {{ skill.files === 1 ? 'file' : 'files' }}
                </CardContent>
            </Card>
        </div>

        <Card>
            <CardHeader><CardTitle>New skill</CardTitle></CardHeader>
            <CardContent>
                <form
                    class="space-y-4"
                    @submit.prevent="form.post('/skills')"
                >
                    <div class="space-y-1.5">
                        <Label for="skill-name">Name</Label>
                        <Input
                            id="skill-name"
                            v-model="form.name"
                            placeholder="release-notes"
                            autocomplete="off"
                            required
                        />
                        <p
                            v-if="form.errors.name"
                            class="text-destructive text-sm"
                        >
                            {{ form.errors.name }}
                        </p>
                    </div>
                    <div class="space-y-1.5">
                        <Label for="skill-description">Description</Label>
                        <Input
                            id="skill-description"
                            v-model="form.description"
                            placeholder="Use when the user asks for release notes."
                            required
                        />
                        <p
                            v-if="form.errors.description"
                            class="text-destructive text-sm"
                        >
                            {{ form.errors.description }}
                        </p>
                    </div>
                    <Button
                        type="submit"
                        :disabled="form.processing"
                    >
                        Create skill
                    </Button>
                </form>
            </CardContent>
        </Card>
    </main>
</template>
