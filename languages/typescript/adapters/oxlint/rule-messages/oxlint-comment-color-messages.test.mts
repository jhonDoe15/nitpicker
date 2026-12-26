import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { ruleMessages } from '../../../preset/eslint-plugin/test-support/engine-cases/asked/asked-rule.mts';
import { createProject, lintProject } from '../test-support/oxlint-project.mts';

const POLICY = `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};
import { nitpickerRules } from ${JSON.stringify(checkoutModuleUrl(new URL('../../../preset/eslint-plugin/index.mjs', import.meta.url)).href)};
export default [
  {
    files: ['src/**/*.{ts,tsx}'],
    languageOptions: { parser: tseslint.parser },
    plugins: { nitpicker: nitpickerRules },
    rules: {
      'nitpicker/no-comments': 'error',
      'nitpicker/no-fixed-sleep-synchronization': 'error',
      'nitpicker/react-no-hardcoded-colors': 'error',
    },
  },
];
`;

const SOURCES = {
  'src/orders.ts': '/** Gets the order id. */\nexport function getOrderId() { return 1; }\n',
  'src/rounding.ts':
    '/**\n * One.\n * Two.\n * Three.\n * Four.\n * Five.\n * Six.\n * Seven.\n * Eight.\n * Nine.\n * Ten.\n * Eleven.\n */\nexport const rounding = 1;\n',
  'src/panel.tsx':
    "export const Panel = () => <div style={{ color: '#336699', background: 'red' }} />;\n",
  'src/tooltip.test.ts':
    "await expect(screen.findByRole('tooltip')).rejects.toThrow();\nawait page.waitForTimeout(500);\ncy.wait(500);\n",
};

type MessageData = Readonly<Record<string, string | number>>;

function textOf(rule: string, messageId: string, data: MessageData = {}) {
  return (ruleMessages(rule)[messageId] ?? '').replaceAll(/\{\{(\w+)\}\}/gu, (_, key: string) =>
    String(data[key]),
  );
}

function finding(rule: string, messageId: string, data?: MessageData) {
  return { ruleId: `nitpicker/${rule}`, messageId, message: textOf(rule, messageId, data) };
}

const EXPECTED = {
  'src/orders.ts': [finding('no-comments', 'restatingDocComment', { name: 'getOrderId' })],
  'src/rounding.ts': [finding('no-comments', 'longDocComment', { lines: 11, limit: 10 })],
  'src/panel.tsx': ['#336699', 'red'].map((color) =>
    finding('react-no-hardcoded-colors', 'hardcodedColor', { color }),
  ),
  'src/tooltip.test.ts': ['negativeTimeoutAssertion', 'playwrightTimeout', 'cypressWait'].map(
    (messageId) =>
      finding('no-fixed-sleep-synchronization', messageId, {
        advanceFakeTime: 'vi.advanceTimersByTime',
      }),
  ),
};

const roots: string[] = [];

afterAll(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

describe('nitpicker rule messages through the oxlint engine', () => {
  it('keeps the doc comment, hard-coded color and wall-clock wait messages with their data', async () => {
    const root = createProject('nitpicker-oxlint-messages-', { 'policy.mjs': POLICY, ...SOURCES });
    roots.push(root);
    const results = await lintProject({ root, patterns: ['src/**/*.{ts,tsx}'] });

    const messages = Object.fromEntries(
      Object.keys(EXPECTED).map((file) => [
        file,
        results
          .find((result) => result.filePath === path.join(root, file))
          ?.messages.map(({ ruleId, messageId, message }) => ({ ruleId, messageId, message })),
      ]),
    );

    expect(messages).toEqual(EXPECTED);
  });
});
