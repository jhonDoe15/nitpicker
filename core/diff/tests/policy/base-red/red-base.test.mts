import { mkdtempSync, readFileSync, rmSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { type DiffOptions, runQualityDiff } from '../../../comparison/run-diff.mts';
import { runTasksInProcess } from '../../../execution/test-support/in-process-analyzers.mts';
import { fixtureGit, useGitFixtures } from '../../../git/test-support/git-repository.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { renderConsoleSummary } from '../../../reporting/summary.mts';

const specAnalyzerPath = path.join(import.meta.dirname, '../../../fixtures/spec-analyzer.mjs');
const outputs: string[] = [];
const { createGitRepository } = useGitFixtures();

afterEach(() => {
  for (const output of outputs.splice(0)) {
    rmSync(output, { recursive: true, force: true });
  }
});

function analyzer(name: string, dependencies: readonly string[] = []) {
  return {
    name,
    version: '1.0.0',
    configurationHash: 'fixture',
    exclusions: [],
    reportedTools: ['ruff', 'crap'],
    dependencies,
    createInvocation: (context: unknown) => ({
      command: process.execPath,
      args: [specAnalyzerPath, '--root', textOf(fieldOf(context, 'projectRoot')), '--name', name],
      cwd: textOf(fieldOf(context, 'projectRoot')),
    }),
  };
}

function testsFailed(tool: string, rule = 'tests-failed') {
  return {
    tool,
    rule,
    path: '.',
    identity: rule,
    message: 'tests/test_a.py::test_a fails',
    classification: 'tool-error',
  };
}

function crap(identity: string, filePath: string, location: object) {
  return {
    tool: 'crap',
    rule: 'crap-score-limit',
    path: filePath,
    identity,
    message: `${identity} is too complex`,
    classification: 'enforceable',
    location,
  };
}

function lint(identity: string) {
  return {
    tool: 'ruff',
    rule: 'F401',
    path: 'src/legacy.py',
    identity,
    message: `${identity} is unused`,
    classification: 'enforceable',
  };
}

function labelOf(entry: unknown, ...keys: readonly string[]): string {
  return keys.map((key) => textOf(fieldOf(entry, key))).join('/');
}

const LEGACY = Array.from({ length: 12 }, (_, index) => `line ${String(index + 1)}\n`).join('');

type Head = {
  readonly specs: unknown;
  readonly files?: Readonly<Record<string, string>>;
  readonly remove?: readonly string[];
};

async function compare({
  base,
  head,
  analyzers,
  baseFiles = {},
}: {
  readonly base: unknown;
  readonly head: Head;
  readonly analyzers: DiffOptions['analyzers'];
  readonly baseFiles?: Readonly<Record<string, string>>;
}) {
  const repository = createGitRepository({
    'analyzer.json': `${JSON.stringify(base)}\n`,
    'src/legacy.py': LEGACY,
    ...baseFiles,
  });
  const write = (relativePath: string, contents: string) => {
    mkdirSync(path.dirname(path.join(repository.root, relativePath)), { recursive: true });
    writeFileSync(path.join(repository.root, relativePath), contents);
  };
  write('analyzer.json', `${JSON.stringify(head.specs)}\n`);
  write('head.txt', 'head\n');
  for (const [relativePath, contents] of Object.entries(head.files ?? {})) {
    write(relativePath, contents);
  }
  for (const relativePath of head.remove ?? []) {
    rmSync(path.join(repository.root, relativePath));
  }
  fixtureGit(repository.root, ['add', '-A']);
  fixtureGit(repository.root, ['-c', 'core.hooksPath=/dev/null', 'commit', '-q', '-m', 'head']);
  const outputRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-red-base-'));
  outputs.push(outputRoot);
  const report = await runQualityDiff({
    repositoryRoot: repository.root,
    projectRelativePath: '.',
    requestedBaseRef: repository.baseSha,
    outputRoot,
    analyzers,
    runTasks: runTasksInProcess,
  });
  return { report, outputRoot };
}

const editedLine = LEGACY.replace('line 8\n', 'line 8 edited\n');

describe('a base whose tests fail', () => {
  const crapChain = () => [analyzer('coverage'), analyzer('crap', ['coverage'])];

  it('judges the checks that need test results on added files and edited lines only', async () => {
    const { report } = await compare({
      analyzers: crapChain(),
      base: { coverage: [testsFailed('coverage')] },
      head: {
        specs: {
          coverage: [],
          crap: [
            crap('legacy-untouched', 'src/legacy.py', { line: 2, endLine: 4 }),
            crap('legacy-edited', 'src/legacy.py', { line: 6, endLine: 9 }),
            crap('added-file', 'src/added.py', { line: 1 }),
          ],
        },
        files: { 'src/legacy.py': editedLine, 'src/added.py': 'print(1)\n' },
      },
    });

    expect({
      status: fieldOf(report.summary, 'overallStatus'),
      newEnforceable: fieldOf(report.summary, 'newEnforceableFindings'),
      new: report.newFindings.map(({ identity }) => identity),
      unchanged: report.unchangedFindings.map(({ identity }) => identity),
      toolErrors: report.toolErrors,
    }).toEqual({
      status: 'completed',
      newEnforceable: 2,
      new: ['added-file', 'legacy-edited'],
      unchanged: ['legacy-untouched'],
      toolErrors: [],
    });
  });

  it('records one note and does not label the dependent analyzer as skipped', async () => {
    const { report, outputRoot } = await compare({
      analyzers: crapChain(),
      base: { coverage: [testsFailed('coverage')] },
      head: { specs: { coverage: [], crap: [] } },
    });

    const notes = [
      {
        tool: 'coverage',
        snapshot: 'base',
        rule: 'tests-failed',
        path: '.',
        message: 'tests/test_a.py::test_a fails',
      },
    ];
    expect({
      notes: report.notes,
      notesFile: parseJson(readFileSync(path.join(outputRoot, 'notes.json'), 'utf8')),
      skipped: listOf(fieldOf(report.summary, 'tools')).map((tool) =>
        fieldOf(tool, 'skippedBecause'),
      ),
      text: readFileSync(path.join(outputRoot, 'report.txt'), 'utf8').includes(
        'Notes:\ncoverage (base): tests/test_a.py::test_a fails\n',
      ),
    }).toEqual({ notes, notesFile: notes, skipped: [undefined, undefined], text: true });
  });

  it('says so in the console summary without failing', async () => {
    const { report } = await compare({
      analyzers: crapChain(),
      base: { coverage: [testsFailed('coverage')] },
      head: { specs: { coverage: [], crap: [] } },
    });

    expect(renderConsoleSummary(report, { color: false, details: false })).toBe(
      [
        '',
        'Quality gate summary',
        '✓ No new enforceable violations',
        "Note: the project's tests fail on the base (coverage).",
        'Coverage, CRAP, mutation, slow-test and test-console results are unknown there, ' +
          'so only added files and edited lines are judged on them.',
        'Full diagnostics: reports/quality/diff/combined/report.txt',
        '',
      ].join('\n'),
    );
  });

  it('keeps comparing the other findings of the same analyzer with the base', async () => {
    const { report } = await compare({
      analyzers: [analyzer('python')],
      base: { python: [testsFailed('python'), lint('old')] },
      head: {
        specs: {
          python: [
            lint('old'),
            lint('added'),
            crap('legacy-untouched', 'src/legacy.py', { line: 2, endLine: 4 }),
          ],
        },
      },
    });

    expect({
      status: fieldOf(report.summary, 'overallStatus'),
      new: report.newFindings.map(({ identity }) => identity),
      unchanged: report.unchangedFindings.map(({ identity }) => identity),
      notes: report.notes.map((note) => labelOf(note, 'tool', 'rule')),
    }).toEqual({
      status: 'completed',
      new: ['added'],
      unchanged: ['legacy-untouched', 'old'],
      notes: ['python/tests-failed'],
    });
  });

  it('treats a skipped mutation run next to a failing test run like a red base', async () => {
    const { report } = await compare({
      analyzers: [analyzer('coverage'), analyzer('mutation')],
      base: {
        coverage: [testsFailed('coverage')],
        mutation: [testsFailed('mutation', 'tests-failed-skipped')],
      },
      head: {
        specs: {
          coverage: [],
          mutation: [
            {
              tool: 'mutation',
              rule: 'mutant-survived',
              path: 'src/legacy.py',
              identity: 'old-mutant',
              message: 'survived',
              classification: 'enforceable',
              location: { line: 3 },
            },
          ],
        },
      },
    });

    expect({
      status: fieldOf(report.summary, 'overallStatus'),
      new: report.newFindings.length,
      unchanged: report.unchangedFindings.map(({ identity }) => identity),
      notes: report.notes.map((note) => labelOf(note, 'tool', 'rule')),
    }).toEqual({
      status: 'completed',
      new: 0,
      unchanged: ['old-mutant'],
      notes: ['coverage/tests-failed'],
    });
  });

  it('keeps a base whose tests did not run a tool error', async () => {
    const { report } = await compare({
      analyzers: [analyzer('coverage')],
      base: { coverage: [testsFailed('coverage', 'tests-not-run')] },
      head: { specs: { coverage: [] } },
    });

    expect({
      status: fieldOf(report.summary, 'overallStatus'),
      toolErrors: report.toolErrors.map((note) => labelOf(note, 'tool', 'snapshot', 'rule')),
      notes: report.notes,
    }).toEqual({ status: 'tool-error', toolErrors: ['coverage/base/tests-not-run'], notes: [] });
  });

  it('judges only the modules whose tests fail as unknown', async () => {
    const failing = { ...testsFailed('python'), symbol: 'core' };
    const { report } = await compare({
      analyzers: [analyzer('python')],
      base: { python: [failing] },
      head: {
        specs: {
          python: [
            crap('in-failing-module', 'core/a.py', { line: 2, endLine: 4 }),
            crap('in-green-module', 'api/a.py', { line: 2, endLine: 4 }),
          ],
        },
      },
    });

    expect({
      new: report.newFindings.map(({ identity }) => identity),
      unchanged: report.unchangedFindings.map(({ identity }) => identity),
    }).toEqual({ new: ['in-green-module'], unchanged: ['in-failing-module'] });
  });

  it('counts every test result of the head as new when the change removes tests', async () => {
    const { report } = await compare({
      analyzers: crapChain(),
      base: { coverage: [testsFailed('coverage')] },
      head: {
        specs: {
          coverage: [],
          crap: [crap('legacy-untouched', 'src/legacy.py', { line: 2, endLine: 4 })],
        },
        remove: ['tests/test_old.py'],
      },
      baseFiles: { 'tests/test_old.py': 'def test_a():\n    assert True\n' },
    });

    expect({
      new: report.newFindings.map(({ identity }) => identity),
      notes: report.notes.map((note) => labelOf(note, 'tool', 'snapshot', 'rule')),
    }).toEqual({
      new: ['legacy-untouched'],
      notes: ['coverage/base/tests-failed', 'nitpicker/head/tests-removed'],
    });
  });

  it('counts only the test results of code reached by a removed test when base tests were not run', async () => {
    const { report } = await compare({
      analyzers: crapChain(),
      base: { coverage: [testsFailed('coverage', 'tests-not-run-on-base')] },
      head: {
        specs: {
          coverage: [],
          crap: [
            crap('direct-import', 'src/target.ts', { line: 2, endLine: 4 }),
            crap('transitive-import', 'src/util.ts', { line: 2, endLine: 4 }),
            crap('legacy-untouched', 'src/legacy.py', { line: 2, endLine: 4 }),
          ],
        },
        remove: ['tests/old.test.ts'],
      },
      baseFiles: {
        'tests/old.test.ts': "import { target } from '../src/target.ts';\n",
        'src/target.ts': "export { target } from './util.ts';\n",
        'src/util.ts': 'export const target = 1;\n',
      },
    });

    expect({
      new: report.newFindings.map(({ identity }) => identity),
      unchanged: report.unchangedFindings.map(({ identity }) => identity),
      notes: report.notes.map((note) => labelOf(note, 'tool', 'snapshot', 'rule')),
    }).toEqual({
      new: ['direct-import', 'transitive-import'],
      unchanged: ['legacy-untouched'],
      notes: ['coverage/base/tests-not-run-on-base', 'nitpicker/head/tests-removed'],
    });
  });

  it('counts every test result as new when a removed test imports nothing it can resolve', async () => {
    const { report } = await compare({
      analyzers: crapChain(),
      base: { coverage: [testsFailed('coverage', 'tests-not-run-on-base')] },
      head: {
        specs: {
          coverage: [],
          crap: [crap('legacy-untouched', 'src/legacy.py', { line: 2, endLine: 4 })],
        },
        remove: ['tests/old.test.ts'],
      },
      baseFiles: { 'tests/old.test.ts': "import { target } from '@app/target';\n" },
    });

    expect(report.newFindings.map(({ identity }) => identity)).toEqual(['legacy-untouched']);
  });

  it('counts a deletion inside a function as an edit of that function', async () => {
    const { report } = await compare({
      analyzers: crapChain(),
      base: { coverage: [testsFailed('coverage')] },
      head: {
        specs: {
          coverage: [],
          crap: [
            crap('shrunk', 'src/legacy.py', { line: 2, endLine: 9 }),
            crap('beside', 'src/legacy.py', { line: 10, endLine: 12 }),
          ],
        },
        files: { 'src/legacy.py': LEGACY.replace('line 5\n', '') },
      },
    });

    expect({
      new: report.newFindings.map(({ identity }) => identity),
      unchanged: report.unchangedFindings.map(({ identity }) => identity),
    }).toEqual({ new: ['shrunk'], unchanged: ['beside'] });
  });

  it('still fails when the head tests fail', async () => {
    const { report } = await compare({
      analyzers: crapChain(),
      base: { coverage: [] },
      head: { specs: { coverage: [testsFailed('coverage')] } },
    });

    expect({
      status: fieldOf(report.summary, 'overallStatus'),
      toolErrors: report.toolErrors.map((note) => labelOf(note, 'tool', 'snapshot', 'rule')),
      notes: report.notes,
    }).toEqual({ status: 'tool-error', toolErrors: ['coverage/head/tests-failed'], notes: [] });
  });

  it('lists both snapshots when the tests fail on both', async () => {
    const { report } = await compare({
      analyzers: crapChain(),
      base: { coverage: [testsFailed('coverage')] },
      head: { specs: { coverage: [testsFailed('coverage')] } },
    });

    expect({
      status: fieldOf(report.summary, 'overallStatus'),
      toolErrors: report.toolErrors.map((note) => labelOf(note, 'tool', 'snapshot', 'rule')),
      notes: report.notes,
    }).toEqual({
      status: 'tool-error',
      toolErrors: ['coverage/base/tests-failed', 'coverage/head/tests-failed'],
      notes: [],
    });
  });

  it('stays a tool error when the base fails for another reason as well', async () => {
    const crashed = {
      ...testsFailed('coverage'),
      rule: 'coverage-failed',
      identity: 'coverage-failed',
    };
    const { report } = await compare({
      analyzers: crapChain(),
      base: { coverage: [testsFailed('coverage'), crashed] },
      head: { specs: { coverage: [] } },
    });

    expect({
      status: fieldOf(report.summary, 'overallStatus'),
      toolErrors: report.toolErrors.map((note) => labelOf(note, 'tool', 'snapshot', 'rule')),
      notes: report.notes,
    }).toEqual({
      status: 'tool-error',
      toolErrors: ['coverage/base/coverage-failed', 'coverage/base/tests-failed'],
      notes: [],
    });
  });
});
