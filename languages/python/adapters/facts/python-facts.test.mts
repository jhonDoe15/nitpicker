import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  BASE_FACTS_REPORT,
  collectFacts,
  FACTS_REPORT,
  FACTS_TOOL,
  readFactImports,
} from './python-facts.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { scannedFile } from './test-support/scanned-file.mts';
import { recordingRun } from '../test-support/runs/recording-run.mts';
import { readFactFindings } from '../typed/report/report-views.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

function definition(file: string, name: string, line: number, body: readonly string[] = ['1']) {
  const tokens = ['def', name, '(', ')', ':', 'return', ...body];
  return {
    file,
    name,
    kind: 'function',
    line,
    lines: 2,
    exported: true,
    tokens,
    literal: false,
    usedLocally: false,
    text: `function|${tokens.join(' ')}`,
    key: `key-${name}`,
    entry: false,
  };
}

const FACTS = {
  modules: [
    { file: 'src/shop/__init__.py', role: 'production', entry: false, module: 'shop' },
    { file: 'src/shop/helpers.py', role: 'production', entry: false, module: 'shop.helpers' },
    { file: 'tests/test_helpers.py', role: 'test', entry: false },
  ],
  packages: [{ root: '', published: false }],
  definitions: [
    definition('src/shop/helpers.py', 'helper', 1),
    definition('tests/test_helpers.py', 'test_helper', 4),
  ],
  imports: [
    {
      from: 'tests/test_helpers.py',
      to: 'src/shop/helpers.py',
      names: [{ name: 'helper' }],
      reexport: false,
    },
  ],
  docComments: [],
  nearDuplicateUnits: [],
};

function reportRootWith(facts: unknown, baseFacts?: unknown): string {
  const reportRoot = temporaryRoot('nitpicker-python-facts-');
  if (facts !== undefined) {
    writeFileSync(path.join(reportRoot, FACTS_REPORT), JSON.stringify(facts));
  }
  if (baseFacts !== undefined) {
    writeFileSync(path.join(reportRoot, BASE_FACTS_REPORT), JSON.stringify(baseFacts));
  }
  return reportRoot;
}

const SUM = Array.from({ length: 10 }, (_, index) => [String(index), '+']).flat();
const EDITED_SUM = SUM.with(0, '7');

function siblingFacts(sums: Readonly<Record<string, readonly string[]>>) {
  return {
    ...FACTS,
    modules: Object.keys(sums).map((file) => ({ file, role: 'production', entry: false })),
    definitions: Object.entries(sums).map(([file, body]) => definition(file, 'total', 1, body)),
    imports: [],
  };
}

function rowsOf(findings: readonly { rule: string; path: string; identity: string }[]) {
  return findings.map(({ rule, path: file, identity }) => [rule, file, identity]);
}

describe('the shared fact rules over the Python facts', () => {
  it('reports a module only the tests use', () => {
    const findings = readFactFindings(reportRootWith(FACTS));

    expect(findings.map(({ tool, rule, path: file }) => [tool, rule, file])).toEqual([
      [FACTS_TOOL, 'test-only-export', 'src/shop/helpers.py'],
    ]);
  });

  it('leaves out a finding a top-level exception lifts', () => {
    const exceptions = [{ rule: 'test-only-export', paths: ['src/shop/**'], reason: 'r' }];

    expect(readFactFindings(reportRootWith(FACTS), { exceptions })).toEqual([]);
  });

  it('reports a docstring that only restates its name unless its sections say more', () => {
    const comment = { file: 'src/shop/helpers.py', line: 2, name: 'helper', lines: ['Helper.'] };
    const exceptions = [{ rule: 'test-only-export', paths: ['src/shop/**'], reason: 'r' }];
    const findingsOf = (detailed: boolean) =>
      readFactFindings(reportRootWith({ ...FACTS, docComments: [{ ...comment, detailed }] }), {
        exceptions,
      });

    expect(rowsOf(findingsOf(false))).toEqual([
      ['doc-comment-content', 'src/shop/helpers.py', 'doc-comment:helper:restating'],
    ]);
    expect(findingsOf(true)).toEqual([]);
  });

  it.each(['doc-comment-content', 'facts/doc-comment-content'])(
    'lifts a docstring finding with an exception for %s',
    (rule) => {
      const comment = { file: 'src/shop/helpers.py', line: 2, name: 'helper', lines: ['Helper.'] };
      const exceptions = [
        { rule: 'test-only-export', paths: ['src/shop/**'], reason: 'r' },
        { rule, paths: ['src/shop/helpers.py'], reason: 'r' },
      ];

      expect(
        readFactFindings(reportRootWith({ ...FACTS, docComments: [comment] }), { exceptions }),
      ).toEqual([]);
    },
  );

  it('reads the base facts for an edit to one of two copies', () => {
    const base = siblingFacts({ 'src/shop/a.py': SUM, 'src/shop/b.py': SUM });
    const head = siblingFacts({ 'src/shop/a.py': EDITED_SUM, 'src/shop/b.py': SUM });

    expect(rowsOf(readFactFindings(reportRootWith(head, base)))).toEqual([
      ['sibling-copy-edit', 'src/shop/a.py', 'sibling-copy:total'],
    ]);
    expect(readFactFindings(reportRootWith(head))).toEqual([]);
  });

  it('follows the moves file to the base copy of a moved module', () => {
    const base = siblingFacts({ 'src/shop/old.py': SUM, 'src/shop/b.py': SUM });
    const head = siblingFacts({ 'src/shop/a.py': EDITED_SUM, 'src/shop/b.py': SUM });
    const reportRoot = reportRootWith(head, base);
    const baselineMovesFile = path.join(reportRoot, 'moves.json');
    writeFileSync(baselineMovesFile, JSON.stringify([['src/shop/old.py', 'src/shop/a.py']]));

    expect(readFactFindings(reportRoot)).toEqual([]);
    expect(rowsOf(readFactFindings(reportRoot, { baselineMovesFile }))).toEqual([
      ['sibling-copy-edit', 'src/shop/a.py', 'sibling-copy:total'],
    ]);
  });

  it('finds nothing when the facts step wrote no report', () => {
    expect(readFactFindings(reportRootWith(undefined))).toEqual([]);
  });

  it('reads the imports between production modules for co-change dependencies', () => {
    const production = {
      from: 'src/shop/__init__.py',
      to: 'src/shop/helpers.py',
      names: [{ name: 'helper' }],
    };
    const facts = { ...FACTS, imports: [...FACTS.imports, production] };

    expect(readFactImports(reportRootWith(facts))).toEqual([production]);
    expect(readFactImports(reportRootWith(undefined))).toBeUndefined();
  });
});

type Files = Readonly<Record<string, string>>;

const definingFile = (definitions: readonly string[] = []) =>
  scannedFile({
    definitions: definitions.map((name) => ({
      name,
      kind: 'constant',
      tag: 'constant',
      line: 1,
      lines: 1,
      exported: true,
      usedLocally: false,
      literal: false,
      tokens: [name],
      free: [],
    })),
    exports: { all: [], reexports: [] },
  });

function projectWith(files: Files): string {
  const root = temporaryRoot('nitpicker-python-facts-project-');
  writeFiles(root, files);
  return root;
}

function collect(
  files: Files,
  {
    scanned = {},
    sourceRoots = ['src'],
    ...context
  }: {
    scanned?: unknown;
    sourceRoots?: readonly string[];
    projectRoot?: string;
    snapshot?: 'head';
    baselineRoot?: string;
  } = {},
) {
  const projectRoot = context.projectRoot ?? projectWith(files);
  const reportRoot = temporaryRoot('nitpicker-python-facts-report-');
  const { calls, run } = recordingRun(JSON.stringify(scanned));
  const report = collectFacts(
    { snapshot: 'base', ...context, projectRoot, reportRoot, project: { sourceRoots } },
    run,
  );
  return { report, reportRoot, calls };
}

function stored(reportRoot: string, file: string): unknown {
  return parseJson(readFileSync(path.join(reportRoot, file), 'utf8'));
}

describe('collecting the Python facts', () => {
  const source = 'src/shop/admin.py';

  it('asks the interpreter for the production, test and migration files', () => {
    const files = {
      [source]: '',
      'src/shop/migrations/0001.py': '',
      'tests/test_admin.py': '',
    };
    const { report, reportRoot, calls } = collect(files, {
      scanned: { [source]: definingFile() },
    });

    expect(calls.map(({ options }) => options)).toEqual([{ rule: 'facts-failed' }]);
    expect(listOf(fieldOf(calls[0]?.request, 'files'))).toEqual([
      'src/shop/admin.py',
      'src/shop/migrations/0001.py',
      'tests/test_admin.py',
    ]);
    expect(stored(reportRoot, FACTS_REPORT)).toEqual(report);
  });

  it('does not start the interpreter for a project without Python files', () => {
    const { report, calls } = collect({});

    expect(calls).toEqual([]);
    expect(report.modules).toEqual([]);
  });

  it('refuses a scan that is no object by file', () => {
    expect(() => collect({ [source]: '' }, { scanned: [] })).toThrow(
      new TypeError('The facts scan output is malformed'),
    );
  });

  it('stores the facts of the baseline for the head snapshot only', () => {
    const files = { [source]: '' };
    const baselineRoot = projectWith(files);
    const { reportRoot, calls } = collect(files, { snapshot: 'head', baselineRoot });

    expect(calls.map(({ request }) => fieldOf(request, 'root'))).toEqual([
      expect.any(String),
      baselineRoot,
    ]);
    expect(stored(reportRoot, BASE_FACTS_REPORT)).toEqual(stored(reportRoot, FACTS_REPORT));
    expect(collect(files, { baselineRoot }).calls).toHaveLength(1);
  });

  it.each<[string, Files, readonly string[], boolean]>([
    ['nothing says so', {}, [], false],
    ['it has a manage.py', { 'manage.py': '' }, [], true],
    ['a production file configures the installed apps', {}, ['INSTALLED_APPS'], true],
    ['it depends on Django', { 'requirements.txt': 'django\n' }, [], true],
    ['another package is its only dependency', { 'requirements.txt': 'rich\n' }, [], false],
  ])('takes a project for a Django application when %s', (_, files, names, entry) => {
    const { report } = collect(
      { [source]: '', ...files },
      { scanned: { [source]: definingFile(names) } },
    );

    expect(report.modules.map((module) => module.entry)).toEqual([entry]);
  });

  it('scopes definitions to the nearest folder that holds a distribution', () => {
    const scanned = {
      'libs/pay/pay/a.py': definingFile(['A']),
      'libs/pay/pay/b.py': definingFile(['B']),
      'libs/plain.py': definingFile(['C']),
    };
    const files = {
      'libs/pay/pyproject.toml': '',
      ...Object.fromEntries(Object.keys(scanned).map((file) => [file, ''])),
    };
    const { report } = collect(files, { scanned, sourceRoots: ['libs'] });

    expect(report.definitions.map(({ name, package: owner }) => [name, owner])).toEqual([
      ['A', 'libs/pay'],
      ['B', 'libs/pay'],
      ['C', undefined],
    ]);
  });

  it('looks for no distribution outside the project', () => {
    const parent = projectWith({ 'pyproject.toml': '', 'lib/a.py': '', 'app/keep.txt': '' });
    const { report } = collect(
      {},
      {
        projectRoot: path.join(parent, 'app'),
        sourceRoots: ['../lib'],
        scanned: { '../lib/a.py': definingFile(['A']) },
      },
    );

    expect(report.definitions.map(({ name, package: owner }) => [name, owner])).toEqual([
      ['A', undefined],
    ]);
  });
});

describe('a stored report that leaves parts out', () => {
  it('has no imports', () => {
    expect(readFactImports(reportRootWith({}))).toEqual([]);
  });

  it('follows the configured layout', () => {
    const layout = { featureRoots: [] };

    expect(rowsOf(readFactFindings(reportRootWith(FACTS), { layout }))).toEqual([
      ['test-only-export', 'src/shop/helpers.py', expect.any(String)],
    ]);
  });
});
