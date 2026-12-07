import type { Meta, StoryObj } from '@storybook/vue3-vite';
import ConnectorSettingsForm from './ConnectorSettingsForm.vue';
import { connector, jira } from './connectorStories';

const meta = {
    title: 'Connectors/ConnectorSettingsForm',
    component: ConnectorSettingsForm,
    args: { kind: 'jira', definition: jira, connector },
    decorators: [() => ({ template: '<div class="max-w-2xl"><story /></div>' })],
} satisfies Meta<typeof ConnectorSettingsForm>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const Disabled: Story = { args: { connector: { ...connector, enabled: false } } };
