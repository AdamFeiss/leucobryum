import type { Meta, StoryObj } from '@storybook/vue3-vite';
import WorkflowEditor from './WorkflowEditor.vue';
import { events, jira, steps } from './connectorStories';

const meta = {
    title: 'Connectors/WorkflowEditor',
    component: WorkflowEditor,
    args: { kind: 'jira', definition: jira, events, steps },
    decorators: [() => ({ template: '<div class="max-w-4xl"><story /></div>' })],
} satisfies Meta<typeof WorkflowEditor>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Preset: Story = {};
export const Empty: Story = { args: { steps: [] } };
