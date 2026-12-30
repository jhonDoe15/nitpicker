import { cpSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { withEngineNotices } from '../../../../shared/engine/notices/notice-scope.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { useTemporaryProjects } from '../test-support/temporary-projects.mts';
import { structureFindings } from './structure-findings.mts';
import type { PolicyInput } from './test-support/policy-views.mts';
import { findingsOfRules } from './test-support/rule-findings.mts';

const { emptyProject, projectWith } = useTemporaryProjects('nitpicker-function-metrics-');

function rowsOf(rule: string, projectRoot: string, policy: PolicyInput = {}) {
  return findingsOfRules([rule], { projectRoot, policy: { metrics: true, ...policy } }).map(
    (finding) => [finding.path, finding.symbol, fieldOf(finding, 'metrics')] as const,
  );
}

function metricsOf(text: string, file = 'src/a.ts') {
  const rows = rowsOf('function-structure', projectWith({ [file]: text }));
  return rows.map(([, name, metrics]) => [name, metrics]);
}

function figures(lines: number, statements: number, maxControlNesting: number, parameters: number) {
  return { lines, statements, maxControlNesting, parameters };
}

describe('the metrics of a function', () => {
  it.each([
    [
      'a simple one',
      'export function add(left: number, right: number): number { return left + right; }\n',
      [['add', figures(1, 1, 0, 2)]],
    ],
    [
      'a `this` parameter, which no caller passes',
      'export function bind(this: Window, first: number, second: number) {}\n',
      [['bind', figures(1, 0, 0, 2)]],
    ],
    [
      'an overload signature',
      'export function pick(a: string): void;\n',
      [['pick', figures(1, 0, 0, 1)]],
    ],
    [
      'a curried one, once and with the statements of its last body',
      'export const wrap = (a: number, b: number) => (c: number) => {\n  const sum = a + b + c;\n  return sum;\n};\n',
      [['wrap', figures(4, 2, 0, 2)]],
    ],
    [
      'one that does more than return the next function',
      'export const staged = (a: number) => {\n  const doubled = a * 2;\n  return (b: number) => doubled + b;\n};\n',
      [
        ['staged', figures(4, 2, 0, 1)],
        ['staged.<anonymous>', figures(1, 0, 0, 1)],
      ],
    ],
    [
      'one without a name, wherever it stands',
      '\nconsume([\n  () => true,\n]);\n',
      [['<anonymous>', figures(1, 0, 0, 0)]],
    ],
  ])('takes %s', (_title, text, expected) => {
    expect(metricsOf(text)).toEqual(expected);
  });

  it('reads JSX', () => {
    const text =
      'export function NameList({ names }) {\n  return <ul>{names.map((name) => <li key={name}>{name}</li>)}</ul>;\n}\n';

    expect(metricsOf(text, 'src/list.tsx')).toEqual([
      ['NameList', figures(3, 1, 0, 1)],
      ['NameList.<anonymous>', figures(1, 0, 0, 1)],
    ]);
  });

  it('reads a script with syntax only sloppy mode allows', () => {
    const text = 'function executable(path) {\n  chmod(path, 0755);\n}\n';

    expect(metricsOf(text, 'src/mode.js')).toEqual([['executable', figures(3, 1, 0, 1)]]);
  });

  it.each([
    ['if (a === 1) { return 1; }', 1],
    ['if (a === 1) { return 1; } else if (a === 2) { return 2; } else { return 4; }', 1],
    ['if (a === 1) { return 1; } else { if (b) { return 2; } }', 2],
    ['if (a === 1) { return 1; } else if (a === 2) { if (b) { return 2; } }', 2],
    ['for (;;) { if (a === 1) { break; } else if (a === 2) { break; } }', 2],
  ])('nests %s by %i', (body, nesting) => {
    const [[, metrics] = []] = metricsOf(`function f(a: number, b: number) {\n${body}\n}\n`);

    expect(fieldOf(metrics, 'maxControlNesting')).toBe(nesting);
  });
});

describe('the metrics of a project', () => {
  const totals = (root: string) =>
    findingsOfRules(['structure', 'distribution'], {
      projectRoot: root,
      policy: { metrics: true },
    }).map((finding) => [finding.identity, fieldOf(fieldOf(finding, 'metric'), 'value')]);

  it('counts a class with its constructor and accessors as methods', () => {
    const text =
      'export default class { constructor() {} get a() { return 1; } set a(v) {} b = 1; }\n';

    expect(rowsOf('class-structure', projectWith({ 'src/a.ts': text }))).toEqual([
      ['src/a.ts', '<anonymous>', { lines: 1, members: 4, methods: 3 }],
    ]);
  });

  it('sums the files up, without percentiles of what the project does not have', () => {
    expect(totals(projectWith({ 'src/plain.ts': 'export const one = 1;\n' }))).toEqual([
      ['summary:files', 1],
      ['summary:lines', 2],
      ['summary:functions', 0],
      ['summary:classes', 0],
    ]);
  });

  it('says which source root the totals are of when there are several', () => {
    const root = projectWith({ 'src/a.ts': 'export {};\n', 'lib/b.ts': 'export {};\n' });
    const identities = (sourceRoots: string[]) =>
      findingsOfRules(['structure'], {
        projectRoot: root,
        policy: { metrics: true, layout: { sourceRoots } },
      }).map(({ identity }) => identity);

    expect(identities(['src', 'lib'])).toEqual([
      'src|summary:files',
      'src|summary:lines',
      'src|summary:functions',
      'src|summary:classes',
      'lib|summary:files',
      'lib|summary:lines',
      'lib|summary:functions',
      'lib|summary:classes',
    ]);
  });

  it('measures the source files, also in folders called like build output, but no tests', () => {
    const root = emptyProject();
    cpSync(path.join(import.meta.dirname, 'fixtures/project'), root, { recursive: true });

    expect([...new Set(rowsOf('function-structure', root).map(([file]) => file))]).toEqual([
      'src/main/build/folder-named-like-output.ts',
      'src/main/complex.ts',
      'src/main/dist/folder-named-like-output.ts',
      'src/main/generated/folder-named-like-output.ts',
      'src/main/simple.ts',
    ]);
  });

  it('measures the files of a package whose code sits at the project root', () => {
    const text = 'exports.value = function value() { return 1; };\n';
    const files = [
      'index.js',
      'lib/x.js',
      'test/x.test.js',
      'node_modules/dep/index.js',
      'eslint.config.js',
      'dist/bundle.js',
    ];
    const root = projectWith(Object.fromEntries(files.map((file) => [file, text])));
    const policy = { preset: 'javascript', layout: { sourceRoots: ['.'] } };

    expect(rowsOf('function-structure', root, policy).map(([file]) => file)).toEqual([
      'index.js',
      'lib/x.js',
    ]);
  });
});

describe('a file with a syntax error', () => {
  it('is measured when the parser could read on, and named when it could not', () => {
    const root = projectWith({
      'src/octal.ts': 'var a = 010;\nexport function f(b: number) {\n  return a + b;\n}\n',
      'src/broken.ts': 'export function open( {\n',
    });

    expect(rowsOf('function-structure', root).map(([file]) => file)).toEqual(['src/octal.ts']);
    expect(findingsOfRules(['unparsed-file'], { projectRoot: root })).toEqual([
      {
        tool: 'structure',
        rule: 'unparsed-file',
        path: 'src/broken.ts',
        identity: 'unparsed-file',
        message: expect.stringMatching(
          /^structure could not parse src\/broken\.ts \(.+\), so it measured the other files only\.$/u,
        ),
        classification: 'descriptive',
      },
    ]);
  });
});

describe('the structure check without the engine', () => {
  it('says what did not run, and fails when the engine is required', async () => {
    const request = {
      projectRoot: projectWith({ 'src/a.ts': 'export {};\n' }),
      analyzerName: 'structure',
    };
    const { value, runNotes } = await withEngineNotices(() =>
      Promise.resolve(structureFindings(request, { NITPICKER_ENGINE: 'off' })),
    );

    expect(value).toEqual([]);
    expect(runNotes.map(({ message }) => message.split(' did not run')[0])).toContain(
      'The size limits, the checks across all modules of the project and those that need its types',
    );
    expect(() =>
      structureFindings(request, {
        NITPICKER_ENGINE: 'off',
        NITPICKER_STRUCTURE_ENGINE: 'required',
      }),
    ).toThrow('NITPICKER_STRUCTURE_ENGINE=required, but there is no engine binary');
  });
});
