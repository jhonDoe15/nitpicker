import { chmodSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { withEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { lintWithEngine } from './engine-lint.mts';
import { parseOutcome } from './parse-failures.mts';
import { lintReport } from '../../../../../shared/engine/report/test-support/written-report.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-lint-')));
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const file = (name: string) => path.join(root, 'src', name);

function stubEngine(name: string, rows: readonly (readonly unknown[])[], status = 0): string {
  const stub = path.join(root, name);
  writeFileSync(
    stub,
    [
      '#!/bin/sh',
      'while [ $# -gt 0 ]; do',
      '  if [ "$1" = "--out" ]; then out="$2"; fi',
      '  shift',
      'done',
      `echo '${JSON.stringify(lintReport(rows))}' > "$out"`,
      `exit ${String(status)}`,
    ].join('\n'),
  );
  chmodSync(stub, 0o755);
  return stub;
}

const CONFIGS: Readonly<Record<string, unknown>> = {
  [file('a.ts')]: {
    rules: {
      'nitpicker/no-silent-catch': ['warn'],
      'nitpicker/report-module-load-effects': 2,
      'nitpicker/no-dual-write': 'off',
      'nitpicker/no-double-decode': 'unknown',
    },
  },
  [file('b.ts')]: { rules: { 'nitpicker/no-silent-catch': 'error' } },
  [file('c.ts')]: { rules: { 'nitpicker/no-silent-catch': 'error' } },
  [file('d.ts')]: { rules: {} },
};

function fakeEslint(configs: Readonly<Record<string, unknown>>) {
  return {
    isPathIgnored: (name: string) => Promise.resolve(name.endsWith('ignored.ts')),
    calculateConfigForFile: (name: string): Promise<unknown> => Promise.resolve(configs[name]),
  };
}

const ROWS = [
  [file('a.ts'), 'nitpicker/no-silent-catch', 4, 2, 'later', 4, 9],
  [file('a.ts'), 'nitpicker/no-silent-catch', 4, 1, 'earlier'],
  [
    file('a.ts'),
    'nitpicker/report-module-load-effects',
    1,
    1,
    'loads',
    null,
    null,
    [['not-stylesheet', './a.css']],
  ],
  [
    file('a.ts'),
    'nitpicker/report-module-load-effects',
    2,
    1,
    'effects',
    null,
    null,
    [['not-stylesheet', './a']],
  ],
  [file('a.ts'), 'nitpicker/no-dual-write', 3, 1, 'switched off'],
  [file('c.ts'), '!parse', 1, 1, ''],
];

function request(engine: string, files: readonly string[], configs = CONFIGS) {
  return {
    eslint: fakeEslint(configs),
    root,
    files,
    environment: { ...process.env, NITPICKER_ENGINE: engine },
  };
}

describe.skipIf(process.platform === 'win32')('coding standards linted on the engine', () => {
  const working = stubEngine('working.sh', ROWS);

  it('reports the enabled rules whose conditions hold, in place order, and lists unparsed files', async () => {
    const linted = await lintWithEngine(
      request(working, [
        'src/a.ts',
        'src/b.ts',
        'src/c.ts',
        'src/d.ts',
        'src/ignored.ts',
        'src/a.ts',
      ]),
    );

    expect(linted).toEqual({
      results: [
        {
          filePath: file('a.ts'),
          messages: [
            {
              ruleId: 'nitpicker/report-module-load-effects',
              message: 'effects',
              severity: 2,
              line: 2,
              column: 1,
            },
            {
              ruleId: 'nitpicker/no-silent-catch',
              message: 'earlier',
              severity: 1,
              line: 4,
              column: 1,
            },
            {
              ruleId: 'nitpicker/no-silent-catch',
              message: 'later',
              severity: 1,
              line: 4,
              column: 2,
              endLine: 4,
              endColumn: 9,
            },
          ],
        },
        { filePath: file('b.ts'), messages: [] },
      ],
      unparsed: [file('c.ts')],
    });
  });

  it('lints nothing and notes a failure when the engine fails', async () => {
    const failing = stubEngine('failing.sh', [], 1);

    const { value, failures } = await withEngineNotices(() =>
      lintWithEngine(request(failing, ['src/b.ts'])),
    );

    expect(value).toEqual({ results: [], unparsed: [] });
    expect(
      failures.map(({ rule, classification, message }) => [rule, classification, message]),
    ).toEqual([
      [
        'engine-unavailable',
        'tool-error',
        'The coding-standards rules did not run: the engine failed: typescript-lint ended with status 1. ' +
          'nitpicker does not start ESLint or oxlint in their place; install or fix the engine to check them.',
      ],
    ]);
  });

  it('lints nothing and notes it when the engine is missing', async () => {
    const missing = request(path.join(root, 'missing'), ['src/b.ts']);

    const { value, runNotes, failures } = await withEngineNotices(() => lintWithEngine(missing));

    expect([value, runNotes.length, failures]).toEqual([{ results: [], unparsed: [] }, 1, []]);
  });

  it('leaves the files to ESLint when a rule does not run on the engine', async () => {
    const configs = { [file('b.ts')]: { rules: { eqeqeq: 'error' } } };
    expect(await lintWithEngine(request(working, ['src/b.ts'], configs))).toBeUndefined();
  });

  it('leaves the files to ESLint when a rule does not run on the engine, with the engine missing', async () => {
    const configs = { [file('b.ts')]: { rules: { eqeqeq: 'error' } } };
    const missing = request(path.join(root, 'missing'), ['src/b.ts'], configs);

    const { value, runNotes } = await withEngineNotices(() => lintWithEngine(missing));

    expect([value, runNotes]).toEqual([undefined, []]);
  });

  it('reports nothing when no file has an enabled rule', async () => {
    expect(await lintWithEngine(request(working, ['src/d.ts', 'src/ignored.ts']))).toEqual({
      results: [],
      unparsed: [],
    });
  });
});

describe('parseOutcome', () => {
  function configured(config: unknown) {
    return { calculateConfigForFile: (): Promise<unknown> => Promise.resolve(config) };
  }

  function languageWith(parse: (file: unknown, options: unknown) => unknown) {
    return { parse, [Symbol.toStringTag]: 'Language' };
  }

  function written(name: string, text: string): string {
    const target = file(name);
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, text);
    return target;
  }

  it('accepts a file whose config has no parser', async () => {
    const target = written('plain.ts', 'export {};');

    expect(await parseOutcome(configured({ language: {} }), target)).toEqual({
      parsed: true,
      file: target,
    });
  });

  it('accepts a file that a processor handles', async () => {
    const target = written('processed.ts', 'export {};');
    const config = { language: languageWith(() => ({ ok: false })), processor: {} };

    expect(await parseOutcome(configured(config), target)).toEqual({ parsed: true, file: target });
  });

  it('accepts a file the parser reads', async () => {
    const target = written('ok.ts', 'export {};');
    const parsedFiles: unknown[] = [];
    const language = languageWith((parsedFile) => {
      parsedFiles.push(parsedFile);
      return { ok: true };
    });

    expect(await parseOutcome(configured({ language }), target)).toEqual({
      parsed: true,
      file: target,
    });
    expect(parsedFiles).toEqual([
      {
        path: target,
        physicalPath: target,
        body: 'export {};',
        rawBody: 'export {};',
        bom: false,
      },
    ]);
  });

  it('strips a byte order mark and reports the parser errors as fatal messages', async () => {
    const target = written('broken.ts', '\ufeffexport const = ;');
    const parsedFiles: unknown[] = [];
    const language = languageWith((parsedFile) => {
      parsedFiles.push(parsedFile);
      return { ok: false, errors: [{ message: 'Unexpected token', line: 1, column: 14 }, {}] };
    });

    expect(await parseOutcome(configured({ language }), target)).toEqual({
      parsed: false,
      result: {
        filePath: target,
        messages: [
          {
            ruleId: undefined,
            fatal: true,
            severity: 2,
            message: 'Parsing error: Unexpected token',
            line: 1,
            column: 14,
          },
          {
            ruleId: undefined,
            fatal: true,
            severity: 2,
            message: 'Parsing error: undefined',
            line: 0,
            column: 0,
          },
        ],
      },
    });
    expect(parsedFiles).toEqual([
      {
        path: target,
        physicalPath: target,
        body: 'export const = ;',
        rawBody: '\ufeffexport const = ;',
        bom: true,
      },
    ]);
  });
});
