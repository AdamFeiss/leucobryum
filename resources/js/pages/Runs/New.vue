<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { Button, Card, CardContent, CardHeader, CardTitle } from '@aug/digisuite-ui-bundle/ui';
import AppLayout from '../../layouts/AppLayout.vue';

defineOptions({ layout: AppLayout });

const form = useForm({ prompt: '', repo: '', app: '', kind: 'implement' });
</script>

<template>
    <main class="mx-auto max-w-3xl p-6">
        <Card>
            <CardHeader><CardTitle>New run</CardTitle></CardHeader>
            <CardContent>
                <form class="space-y-4" @submit.prevent="form.post('/runs')">
                    <label class="block text-sm">
                        What should the agent do?
                        <textarea v-model="form.prompt" rows="6" class="mt-1 w-full rounded border p-2" required />
                    </label>
                    <p v-if="form.errors.prompt" class="text-sm text-red-600">{{ form.errors.prompt }}</p>
                    <p class="text-muted-foreground text-sm">Leave the repository empty to let the agent pick one.</p>
                    <div class="grid grid-cols-3 gap-3">
                        <label class="block text-sm">
                            Repository
                            <input v-model="form.repo" class="mt-1 w-full rounded border p-2" placeholder="invoicehub" />
                        </label>
                        <label class="block text-sm">
                            pymiddleware app
                            <input v-model="form.app" class="mt-1 w-full rounded border p-2" placeholder="invoicehub" />
                        </label>
                        <label class="block text-sm">
                            Kind
                            <select v-model="form.kind" class="mt-1 w-full rounded border p-2">
                                <option value="implement">implement</option>
                                <option value="explore">explore</option>
                            </select>
                        </label>
                    </div>
                    <Button type="submit" variant="primary" :disabled="form.processing">Start run</Button>
                </form>
            </CardContent>
        </Card>
    </main>
</template>
