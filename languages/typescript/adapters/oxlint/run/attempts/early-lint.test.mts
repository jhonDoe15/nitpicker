import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { spawnJsonAsync } from '../../oxlint-process.mts';
import { removedAfterAll, writeStubEngine } from '../../test-support/engine-stub.mts';
import { createProject, lintProject } from '../../test-support/oxlint-project.mts';

const HANDED_BACK_RULE = 'nitpicker/no-silent-catch';

const root = createProject('nitpicker-oxlint-early-', {
  'policy.mjs': `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};

const rule = {
  meta: { schema: [], messages: { silent: 'silent' } },
  create: (context) => ({ CatchClause: (node) => context.report({ node, messageId: 'silent' }) }),
};

export default [
  {
    files: ['src/**/*.ts'],
    languageOptions: { parser: tseslint.parser },
    plugins: { nitpicker: { rules: { 'no-silent-catch': rule } } },
    rules: { 'no-debugger': 'error', '${HANDED_BACK_RULE}': 'error' },
  },
];
`,
  'src/answered.ts': 'debugger;\n',
  'src/handed-back.ts': 'debugger;\ntry { run(); } catch {}\n',
});
removedAfterAll(root);

describe.skipIf(process.platform === 'win32')('the lint beside the engine', () => {
  it('stands for the files the engine answers, and the others are linted again', async () => {
    const engine = writeStubEngine(root, [
      ['src/handed-back.ts', '_HandBack', 1, 1, HANDED_BACK_RULE],
    ]);
    const linted: string[][] = [];
    const results = await lintProject({
      root,
      patterns: ['src/**/*.ts'],
      environment: { ...process.env, NITPICKER_ENGINE: engine },
      spawnReport: (command, options) => {
        linted.push(command.filter((argument) => argument.startsWith('src/')).sort());
        return spawnJsonAsync(command, options);
      },
    });

    expect(linted).toEqual([['src/answered.ts', 'src/handed-back.ts'], ['src/handed-back.ts']]);
    expect(
      results.map(({ filePath, messages }) => [
        path.basename(filePath),
        messages.map(({ ruleId }) => ruleId),
      ]),
    ).toEqual([
      ['answered.ts', ['no-debugger']],
      ['handed-back.ts', ['no-debugger', HANDED_BACK_RULE]],
    ]);
  });
});
