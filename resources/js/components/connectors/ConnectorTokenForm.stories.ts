import type { Meta, StoryObj } from '@storybook/vue3-vite';
import ConnectorTokenForm from './ConnectorTokenForm.vue';

const meta = {
    title: 'Connectors/ConnectorTokenForm',
    component: ConnectorTokenForm,
    args: { kind: 'jira', label: 'API token', tokenSet: false, confirmWord: 'default' },
    decorators: [() => ({ template: '<div class="max-w-xl"><story /></div>' })],
} satisfies Meta<typeof ConnectorTokenForm>;
export default meta;
type Story = StoryObj<typeof meta>;

export const NoTokenYet: Story = {};
export const TokenStored: Story = { args: { tokenSet: true } };
