// Fixtures shared by the connector stories. They mirror what the Rust server sends.
import type { ConnectorKind, ConnectorState, WorkflowStep } from '@/types';

export const events = [
    { id: 'run.started', label: 'A run starts working' },
    { id: 'run.completed', label: 'A run completes' },
];

export const jira: ConnectorKind = {
    label: 'Jira',
    config: [
        { key: 'base_url', label: 'Address', placeholder: 'https://example.atlassian.net' },
        { key: 'email', label: 'Account email' },
        { key: 'jql', label: 'Tickets to poll (JQL)', wide: true },
    ],
    token_label: 'API token',
    actions: [
        {
            id: 'jira.transition',
            label: 'Move the ticket to a status',
            params: [
                { key: 'to', label: 'Status' },
                { key: 'skip_if_in', label: 'Leave the ticket alone when it is in' },
                { key: 'skip_unless_commits', label: 'Skip an implement run without commits', type: 'bool' },
            ],
        },
        {
            id: 'jira.comment_findings',
            label: 'Comment the findings on the ticket',
            params: [{ key: 'kinds', label: 'Run kinds' }],
        },
    ],
};

export const steps: WorkflowStep[] = [
    {
        id: 'start',
        event: 'run.started',
        action: 'jira.transition',
        enabled: true,
        params: { to: 'In Arbeit', skip_if_in: 'Review' },
    },
    {
        id: 'findings',
        event: 'run.completed',
        action: 'jira.comment_findings',
        enabled: true,
        params: { kinds: 'explore' },
    },
    {
        id: 'review',
        event: 'run.completed',
        action: 'jira.transition',
        enabled: false,
        params: { to: 'Review', skip_unless_commits: true },
    },
];

export const connector: ConnectorState = {
    kind: 'jira',
    enabled: true,
    config: { base_url: 'https://example.atlassian.net', email: 'me@example.com', jql: 'assignee = currentUser()' },
    token_set: true,
    workflow: steps,
};
