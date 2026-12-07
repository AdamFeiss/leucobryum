<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Textarea } from '@/components/ui/textarea';
import { useForm } from '@inertiajs/vue3';

const props = defineProps<{ runId: number }>();

const form = useForm({ text: '' });
const send = () => form.post(`/runs/${props.runId}/message`, { preserveScroll: true, onSuccess: () => form.reset() });
</script>

<template>
    <Card>
        <CardHeader><CardTitle>Message the agent</CardTitle></CardHeader>
        <CardContent>
            <form
                class="space-y-3"
                @submit.prevent="send"
            >
                <Textarea
                    v-model="form.text"
                    rows="3"
                    placeholder="Answer the agent or tell it what to do next. It continues its session."
                    aria-label="Message to the agent"
                    required
                />
                <p
                    v-if="form.errors.text"
                    class="text-destructive text-sm"
                >
                    {{ form.errors.text }}
                </p>
                <Button
                    type="submit"
                    :disabled="form.processing || !form.text.trim()"
                >
                    Send and continue
                </Button>
            </form>
        </CardContent>
    </Card>
</template>
