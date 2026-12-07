<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import AppLayout from '@/layouts/AppLayout.vue';
import { useForm } from '@inertiajs/vue3';

defineOptions({ layout: AppLayout });

const form = useForm({ prompt: '', repo: '', app: '', kind: 'implement' });
</script>

<template>
    <main class="mx-auto max-w-5xl p-6">
        <Card>
            <CardHeader><CardTitle>New run</CardTitle></CardHeader>
            <CardContent>
                <form
                    class="space-y-4"
                    @submit.prevent="form.post('/runs')"
                >
                    <div class="space-y-1.5">
                        <Label for="prompt">What should the agent do?</Label>
                        <Textarea
                            id="prompt"
                            v-model="form.prompt"
                            rows="6"
                            required
                        />
                    </div>
                    <p
                        v-if="form.errors.prompt"
                        class="text-destructive text-sm"
                    >
                        {{ form.errors.prompt }}
                    </p>
                    <p class="text-muted-foreground text-sm">Leave the repository empty to let the agent pick one.</p>
                    <div class="grid grid-cols-3 gap-3">
                        <div class="space-y-1.5">
                            <Label for="repo">Repository</Label>
                            <Input
                                id="repo"
                                v-model="form.repo"
                                placeholder="invoicehub"
                            />
                        </div>
                        <div class="space-y-1.5">
                            <Label for="app">pymiddleware app</Label>
                            <Input
                                id="app"
                                v-model="form.app"
                                placeholder="invoicehub"
                            />
                        </div>
                        <div class="space-y-1.5">
                            <Label>Kind</Label>
                            <Select v-model="form.kind">
                                <SelectTrigger class="w-full"><SelectValue /></SelectTrigger>
                                <SelectContent>
                                    <SelectItem value="implement">implement</SelectItem>
                                    <SelectItem value="explore">explore</SelectItem>
                                </SelectContent>
                            </Select>
                        </div>
                    </div>
                    <Button
                        type="submit"
                        variant="default"
                        :disabled="form.processing"
                    >
                        Start run
                    </Button>
                </form>
            </CardContent>
        </Card>
    </main>
</template>
