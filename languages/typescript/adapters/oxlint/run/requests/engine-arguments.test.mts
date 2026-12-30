import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import { createProject } from '../../test-support/oxlint-project.mts';
import { removedAfterAll, writeStubEngine } from '../../test-support/engine-stub.mts';
import { withEngineLint } from '../engine-pass.mts';

const root = createProject('nitpicker-engine-arguments-', {
  'src/a.ts': 'export const a = 1;\n',
  'src/a.test.ts': 'export const test = 1;\n',
  'src/open.ts': 'export const open = 1;\n',
});
removedAfterAll(root);

const listFile = path.join(root, 'stub-files.tsv');
const argumentsFile = path.join(root, 'stub-arguments.txt');
const stub = writeStubEngine(root, [], { argumentsFile, listFile });

it.skipIf(process.platform === 'win32')(
  'names the rules that are on for a file, unless a comment in it can turn on more',
  async () => {
    const shared = { 'nitpicker/no-silent-catch': 'error', 'no-console': 'error' };
    await withEngineLint(
      {
        plan: {
          groups: [
            { files: ['src/a.ts', 'src/open.ts'], rules: { ...shared, 'no-octal': 'error' } },
            { files: ['src/a.test.ts'], rules: shared },
          ],
          noInlineConfig: ['src/a.ts', 'src/a.test.ts'],
          typedPluginRules: [],
          ruleMessages: {},
          nativeRules: [],
        },
        projectRoot: root,
        projectConfigPath: undefined,
        environment: { ...process.env, NITPICKER_ENGINE: stub },
        timeoutMs: undefined,
      },
      async ({ answer }) => answer,
    );

    const settings = readFileSync(listFile, 'utf8')
      .trim()
      .split('\n')
      .map((line) => line.split('\t').slice(1))
      .map(([file, ...told]) => [file, told.filter((setting) => setting.startsWith('rules='))]);
    expect(settings).toEqual([
      ['src/a.test.ts', ['rules=no-silent-catch']],
      ['src/a.ts', ['rules=eslint/no-octal,no-silent-catch']],
      ['src/open.ts', []],
    ]);
  },
);
