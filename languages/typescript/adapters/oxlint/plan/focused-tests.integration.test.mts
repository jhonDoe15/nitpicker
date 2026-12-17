import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';
import { spawnJsonAsync } from '../oxlint-process.mts';
import { removedAfterAll } from '../test-support/engine-stub.mts';
import { createProject, lintProject } from '../test-support/oxlint-project.mts';

vi.mock('node:child_process', async (importOriginal) => {
  const actual = await importOriginal<typeof import('node:child_process')>();
  return { ...actual, spawnSync: vi.fn(actual.spawnSync) };
});

const focused = "it.only('one', () => {});";

describe.each([
  { name: 'plugin defaults', setting: "'error'", code: focused, bridged: false },
  {
    name: 'policy options',
    setting: "['error', { fixable: false }]",
    code: focused,
    bridged: true,
  },
  {
    name: 'focus in options',
    setting: "'error'",
    code: "it('one', { only: true }, () => {});",
    bridged: true,
  },
])('$name', ({ setting, code, bridged }) => {
  const root = createProject('nitpicker-vitest-focus-', {
    'policy.mjs': `import vitest from ${JSON.stringify(import.meta.resolve('@vitest/eslint-plugin'))};
export default [{ files: ['**/*.ts'], plugins: { vitest }, rules: { 'vitest/no-focused-tests': ${setting} } }];`,
    'src/example.test.ts': `import { it } from 'vitest';\n${code}\n`,
  });
  removedAfterAll(root);

  it('checks one native config and preserves the plugin finding', async () => {
    vi.mocked(spawnSync).mockClear();
    const configs: string[] = [];
    const results = await lintProject({
      root,
      patterns: ['src/**/*.ts'],
      spawnReport(args, options) {
        configs.push(readFileSync(args[args.indexOf('--config') + 1] ?? '', 'utf8'));
        return spawnJsonAsync(args, options);
      },
    });
    const checks = vi
      .mocked(spawnSync)
      .mock.calls.filter(([, args]) => args?.some((arg) => arg.endsWith('-native.json')));
    expect(checks).toHaveLength(1);
    expect(configs.map((config) => config.includes('js-vitest'))).toEqual([bridged]);
    expect(results.flatMap(({ messages }) => messages)).toEqual([
      {
        ruleId: 'vitest/no-focused-tests',
        message: 'Focused tests are not allowed',
        messageId: 'noFocusedTests',
        severity: 2,
        line: 2,
        column: code.indexOf('only') + 1,
        endLine: 2,
        endColumn: code.indexOf('only') + 5,
      },
    ]);
  });
});
