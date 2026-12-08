import { rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import type { LintResult } from '../plan/oxlint-shapes.mts';
import { createProject, lintProject } from '../test-support/oxlint-project.mts';
import { withRejectionsTraced } from './compiler-rejections.mts';

const POLICY = `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};

export default [
  {
    files: ['src/**/*.ts'],
    languageOptions: { parser: tseslint.parser },
    rules: { 'no-debugger': 'error' },
  },
];
`;

const SOURCES = {
  'src/abstract.ts': 'debugger;\nexport abstract class A { abstract m() {} }\n',
  'src/optional.ts': 'debugger;\nexport function f(a?: number, b: number) { return [a, b]; }\n',
  'src/plain.ts': 'debugger;\n',
};

let root: string;
let results: readonly LintResult[];

function summary(entries: readonly LintResult[]) {
  return entries.map(({ filePath, messages }) => [
    path.relative(root, filePath),
    messages.map(({ ruleId, fatal, message }) =>
      fatal === true ? message.slice(0, message.indexOf(':')) : ruleId,
    ),
  ]);
}

beforeAll(async () => {
  root = createProject('nitpicker-oxlint-compiler-', { 'policy.mjs': POLICY, ...SOURCES });
  results = await lintProject({ root, patterns: ['src/**/*.ts'] });
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('files oxlint rejects with a TypeScript error code', () => {
  it('marks only those files and keeps the findings of the others', () => {
    expect(summary(results)).toEqual([
      ['src/abstract.ts', ['TS(1245)']],
      ['src/optional.ts', ['TS(1016)']],
      ['src/plain.ts', ['no-debugger']],
    ]);
  });

  it('keeps the compiler message as the result of those files and lints them no further', () => {
    expect(withRejectionsTraced(results, undefined)).toEqual(results);
  });

  it('traces each rejected file once with the compiler message', () => {
    const traced: string[] = [];
    withRejectionsTraced(results, (line) => traced.push(line));

    expect(traced.map((line) => line.replace(root, '<root>'))).toEqual([
      "nitpicker: <root>/src/abstract.ts is not linted (TS): TS(1245): Method 'm' cannot have an implementation because it is marked abstract.\n",
      'nitpicker: <root>/src/optional.ts is not linted (TS): TS(1016): A required parameter cannot follow an optional parameter.\n',
    ]);
  });
});
