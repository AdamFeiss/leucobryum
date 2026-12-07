import { defineConfigWithVueTs, vueTsConfigs } from '@vue/eslint-config-typescript';
import prettier from 'eslint-config-prettier';
import vue from 'eslint-plugin-vue';

export default defineConfigWithVueTs(
    vue.configs['flat/essential'],
    vueTsConfigs.recommended,
    prettier,
    {
        ignores: [
            'node_modules',
            'target',
            'public',
            'storage',
            'bootstrap/ssr',
            'dist-launcher',
            'dist-storybook',
            'storybook-static',
            'resources/views',
        ],
    },
    {
        rules: {
            curly: ['error', 'all'],
            'vue/multi-word-component-names': 'off',
            '@typescript-eslint/no-explicit-any': 'off',
            '@typescript-eslint/ban-ts-comment': 'off',
            '@typescript-eslint/no-unused-vars': ['error', { ignoreRestSiblings: true }],
            'vue/block-order': ['error', { order: ['script', 'template', 'style'] }],
            'no-console': ['error', { allow: ['debug', 'warn', 'error'] }],
            '@typescript-eslint/consistent-type-imports': [
                'error',
                { prefer: 'type-imports', disallowTypeAnnotations: false },
            ],
            'vue/attributes-order': ['error', { alphabetical: false }],
            'vue/attribute-hyphenation': ['error', 'never'],
            'vue/prop-name-casing': ['error', 'camelCase', { ignoreProps: ['onUpdate:modelValue'] }],
            'vue/no-static-inline-styles': 'error',
            '@typescript-eslint/no-unused-expressions': ['error', { allowTernary: true }],
            'vue/define-macros-order': [
                'error',
                {
                    order: ['defineOptions', 'defineModel', 'defineProps', 'defineEmits', 'defineSlots'],
                    defineExposeLast: true,
                },
            ],
        },
    },
    {
        // Inertia props arrive from the Rust handlers in snake_case.
        files: ['resources/js/pages/**/*.vue'],
        rules: { 'vue/prop-name-casing': 'off' },
    },
    {
        // Vendored component templates declare empty prop interfaces on purpose.
        files: ['resources/js/components/ai-elements/**/*.vue'],
        rules: { '@typescript-eslint/no-empty-object-type': 'off' },
    },
    {
        // Command line tools print to the terminal.
        files: ['mock/check.mjs'],
        rules: { 'no-console': 'off' },
    },
);
