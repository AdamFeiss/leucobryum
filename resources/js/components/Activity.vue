<script setup lang="ts">
import { CodeBlock, CodeBlockActions, CodeBlockCopyButton } from '@/components/ai-elements/code-block';
import {
    Conversation,
    ConversationContent,
    ConversationEmptyState,
    ConversationScrollButton,
} from '@/components/ai-elements/conversation';
import { Message, MessageContent, MessageResponse } from '@/components/ai-elements/message';
import { Reasoning, ReasoningContent, ReasoningTrigger } from '@/components/ai-elements/reasoning';
import { Tool, ToolContent, ToolHeader, ToolInput } from '@/components/ai-elements/tool';
import { describeTool, toItems } from '@/lib/activity';
import type { RunEvent } from '@/types';
import { computed } from 'vue';

const props = defineProps<{ events: RunEvent[] }>();
const items = computed(() => toItems(props.events));

const state = (tool: { output?: string; error?: boolean }) =>
    tool.error ? 'output-error' : tool.output === undefined ? 'input-available' : 'output-available';
</script>

<template>
    <Conversation class="h-[32rem] rounded-md border">
        <ConversationContent class="gap-4">
            <ConversationEmptyState
                v-if="items.length === 0"
                title="Nothing yet"
                description="The agent has not produced any output."
            />
            <template
                v-for="item in items"
                :key="item.id"
            >
                <Message
                    v-if="item.type === 'text'"
                    from="assistant"
                    class="max-w-full"
                >
                    <MessageContent><MessageResponse :content="item.text" /></MessageContent>
                </Message>

                <Reasoning
                    v-else-if="item.type === 'thinking'"
                    :defaultOpen="false"
                >
                    <ReasoningTrigger />
                    <ReasoningContent :content="item.text" />
                </Reasoning>

                <Tool
                    v-else-if="item.type === 'tool'"
                    class="mb-0"
                >
                    <ToolHeader
                        type="dynamic-tool"
                        :toolName="item.name"
                        :title="describeTool(item.name, item.input).title"
                        :state="state(item)"
                    />
                    <ToolContent>
                        <div
                            v-if="describeTool(item.name, item.input).code"
                            class="space-y-2 p-4 pb-0"
                        >
                            <CodeBlock
                                :code="describeTool(item.name, item.input).code"
                                :language="describeTool(item.name, item.input).language as any"
                            >
                                <CodeBlockActions><CodeBlockCopyButton /></CodeBlockActions>
                            </CodeBlock>
                        </div>
                        <ToolInput
                            v-else
                            :input="item.input"
                        />
                        <div
                            v-if="item.output"
                            class="space-y-2 p-4"
                        >
                            <h4 class="text-muted-foreground text-xs font-medium tracking-wide uppercase">
                                {{ item.error ? 'Error' : 'Result' }}
                            </h4>
                            <pre
                                class="max-h-64 overflow-auto rounded-md p-3 font-mono text-xs whitespace-pre-wrap"
                                :class="item.error ? 'bg-destructive/10 text-destructive' : 'bg-muted/50'"
                                >{{ item.output }}</pre>
                        </div>
                    </ToolContent>
                </Tool>

                <div
                    v-else
                    class="text-sm"
                    :class="item.label === 'error' ? 'text-destructive' : ''"
                >
                    <span class="text-muted-foreground text-xs tracking-wide uppercase">{{ item.label }}</span>
                    <MessageResponse
                        v-if="item.markdown"
                        :content="item.text"
                    />
                    <p
                        v-else
                        class="whitespace-pre-wrap"
                    >
                        {{ item.text }}
                    </p>
                </div>
            </template>
        </ConversationContent>
        <ConversationScrollButton />
    </Conversation>
</template>
