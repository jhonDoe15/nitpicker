import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import { lintWithOxlint } from '../oxlint-runner.mts';
import type { LintResult } from '../plan/oxlint-shapes.mts';
import { oxlintOptions, residualRecorder } from '../test-support/oxlint-runs.mts';
import { writeFileTree } from '../../test-support/file-tree.mts';

const packageRoot = path.resolve(import.meta.dirname, '../../../../..');
const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-oxlint-upgrade-')));
const adapters = 'src/main/features/forms/adapters';

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const preset = path.join(packageRoot, 'languages/typescript/preset');

function presetModule(file: string): string {
  return JSON.stringify(checkoutModulePath(`${preset}/${file}`));
}

writeFileTree(root, {
  'policy.mjs': [
    `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
    `import { reactScopeConfigFor } from ${presetModule('eslint-config/react/react-scope.mjs')};`,
    `import { resolveLayout } from ${presetModule('layout.mjs')};`,
    'const parserOptions = { project: true, tsconfigRootDir: import.meta.dirname };',
    'export default [',
    "  { files: ['**/*.{ts,tsx}'], languageOptions: { parser: tseslint.parser, parserOptions } },",
    '  ...(await reactScopeConfigFor(resolveLayout())),',
    '];',
  ],
  'package.json': JSON.stringify({
    name: 'app',
    type: 'module',
    dependencies: { react: '^17.0.2', 'react-dom': '^17.0.2' },
  }),
  'tsconfig.nitpicker.json': JSON.stringify({
    compilerOptions: { strict: true, jsx: 'react-jsx', module: 'NodeNext', types: [] },
    include: ['src/**/*.tsx'],
  }),
  [`${adapters}/input.tsx`]: [
    "import { forwardRef, useRef } from 'react';",
    'export const Input = forwardRef<HTMLInputElement>((props, ref) => <input ref={ref} {...props} />);',
    'export function Table(props: { onRowClick: (id: string) => void }) {',
    '  const latest = useRef(props.onRowClick);',
    '  latest.current = props.onRowClick;',
    "  return <button type='button' onClick={() => { latest.current('a'); }}>row</button>;",
    '}',
  ],
});

const OXLINT_TIMEOUT_MS = 30_000;

describe('rules for a later React major under the oxlint engine', () => {
  let results: LintResult[] = [];

  beforeAll(async () => {
    results = await lintWithOxlint({
      options: oxlintOptions(root, ['src/**/*.tsx']),
      projectConfigPath: path.join(root, 'tsconfig.nitpicker.json'),
      environment: {
        ...process.env,
        NITPICKER_DIFF_ESLINT_POLICY_CONFIG: path.join(root, 'policy.mjs'),
        NITPICKER_DIFF_ESLINT_PROJECT_ROOT: root,
        NITPICKER_DIFF_ESLINT_PROJECT_CONFIG: path.join(root, 'tsconfig.nitpicker.json'),
      },
      runEslintCli: residualRecorder().runEslintCli,
    });
  }, OXLINT_TIMEOUT_MS);

  it('report them on an older React with the major to upgrade to', () => {
    const reports = results
      .flatMap(({ messages }) => messages)
      .filter(({ ruleId }) => ruleId === 'react-x/refs' || ruleId === 'react-x/no-forward-ref')
      .map(({ ruleId, line, message }) => [
        ruleId,
        line,
        /Applies when you upgrade react to (?<major>\d+) or later\.$/u.exec(message)?.groups?.[
          'major'
        ],
      ]);

    expect(reports.toSorted()).toEqual([
      ['react-x/no-forward-ref', 2, '19'],
      ['react-x/refs', 5, '18'],
    ]);
  });
});
