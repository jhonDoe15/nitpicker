import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  architectureFindings,
  statedMessage,
} from '../../../../../languages/typescript/adapters/test-support/graph-check-findings.mts';
import { runQualityDiff } from '../../../comparison/run-diff.mts';
import type { DiffReport } from '../../../comparison/results.mts';
import { fieldAt } from '../../../../../scripts/json/fields.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { configuredAnalyzers } from '../../../../../languages/typescript/preset/diff/configured-analyzers.mts';
import {
  toolRoot,
  useStaticCheckFixtures,
  fixtureAnalyzers,
  policyFiles,
  architectureReport,
} from './test-support/static-check-fixtures.mts';
import { writeFiles } from '../../../git/test-support/fixture-files.mts';
import { commit } from '../../../git/test-support/git-repository.mts';

const packageAnalyzers = configuredAnalyzers({});
const { createRepository } = useStaticCheckFixtures();

function stated(finding: Finding) {
  return { path: finding.path, identity: finding.identity, message: statedMessage(finding) };
}

describe('static differential adapters', () => {
  let difference: DiffReport | undefined;
  async function runStaticDifference(): Promise<DiffReport> {
    if (difference !== undefined) {
      return difference;
    }
    const repository = createRepository({
      ...policyFiles(),
      'src/main/server.ts': 'export const server = true;\n',
      'src/main/auth/logic.ts': 'export const valid: number = 1;\n',
      'src/main/auth/drift.ts': 'export const first={value:1}\n',
      'src/main/ignored/ignored.ts': 'export const ignored=true\n',
      'tests/placeholder.ts': 'export const placeholder = true;\n',
    });
    writeFiles(repository.root, {
      'src/main/auth/logic.ts': [
        "import { server } from '../server.js'",
        "export const valid:number = 'broken'",
        'void server',
        '',
      ].join('\n'),
      'src/main/auth/drift.ts': [
        'export const first={value:1}',
        'export const second={value:2}',
        '',
      ].join('\n'),
    });
    commit(repository.root, 'introduce static findings');

    const previousParallelism = process.env['NITPICKER_MAX_PARALLEL'];
    delete process.env['NITPICKER_MAX_PARALLEL'];
    try {
      difference = await runQualityDiff({
        repositoryRoot: repository.root,
        projectRelativePath: '.',
        headProjectRoot: toolRoot,
        requestedBaseRef: repository.baseRef,
        outputRoot: path.join(repository.root, 'reports/quality/diff'),
        analyzers: fixtureAnalyzers(),
      });
    } finally {
      if (previousParallelism !== undefined) {
        process.env['NITPICKER_MAX_PARALLEL'] = previousParallelism;
      }
    }
    return difference;
  }
  const atPath = (findings: readonly Finding[], filePath: string) =>
    findings.filter((finding) => finding.path === filePath);
  it('reports new formatting, type, and architecture findings', async () => {
    const report = await runStaticDifference();

    expect(report.toolErrors).toEqual([]);
    expect(fieldAt(report.summary, 'overallStatus')).toBe('completed');
    expect(new Set(report.newFindings.map((finding) => finding.tool))).toEqual(
      new Set(['prettier-format', 'typescript-typecheck', 'dependency-architecture']),
    );
    expect(report.newFindings).toEqual([
      {
        tool: 'dependency-architecture',
        rule: 'features-do-not-import-bootstrap',
        path: 'src/main/auth/logic.ts',
        identity: 'target:src/main/server.ts|occurrence:1',
        message: 'src/main/auth/logic.ts must not depend on src/main/server.ts',
        classification: 'enforceable',
      },
      {
        tool: 'prettier-format',
        rule: 'prettier/prettier',
        path: 'src/main/auth/drift.ts',
        identity: 'format-diff:9f7a98502a664a32843099ca',
        message:
          'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
        classification: 'enforceable',
        location: { line: 1, endLine: 2 },
      },
      {
        tool: 'prettier-format',
        rule: 'prettier/prettier',
        path: 'src/main/auth/logic.ts',
        identity: 'format-diff:30a09f8cdd43aeffcc325cbc',
        message:
          'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
        classification: 'enforceable',
        location: { line: 1, endLine: 3 },
      },
      {
        tool: 'typescript-typecheck',
        rule: 'TS2322',
        path: 'src/main/auth/logic.ts',
        identity: 'diagnostic:2322|message:f4d9667471f422b62248edc2|symbol:valid|occurrence:1',
        message: "Type 'string' is not assignable to type 'number'.",
        classification: 'enforceable',
        symbol: 'valid',
        location: { line: 2, column: 14 },
      },
    ]);
  });
  it('reports added formatting drift in an already unformatted file', async () => {
    const report = await runStaticDifference();
    const driftPath = 'src/main/auth/drift.ts';

    expect(report.toolErrors).toEqual([]);
    expect(atPath(report.newFindings, driftPath)).toEqual([
      {
        tool: 'prettier-format',
        rule: 'prettier/prettier',
        path: driftPath,
        identity: 'format-diff:9f7a98502a664a32843099ca',
        message:
          'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
        classification: 'enforceable',
        location: { line: 1, endLine: 2 },
      },
    ]);
    expect(atPath(report.resolvedFindings, driftPath)).toHaveLength(1);
    expect(atPath(report.unchangedFindings, driftPath)).toEqual([]);
  });
  it('canonicalizes equivalent dependency cycle rotations', () => {
    const first = architectureFindings(
      architectureReport(['src/main/b.ts', 'src/main/c.ts', 'src/main/a.ts'], 'src/main/b.ts'),
    );
    const second = architectureFindings(
      architectureReport(['src/main/a.ts', 'src/main/b.ts', 'src/main/c.ts'], 'src/main/a.ts'),
    );

    expect(fieldAt(first, 0, 'identity')).toBe(fieldAt(second, 0, 'identity'));
    expect(fieldAt(first, 0, 'path')).toBe(fieldAt(second, 0, 'path'));
    expect(fieldAt(first, 0, 'path')).toBe('src/main/a.ts');
  });
  it('reports a self-import cycle alongside the other architecture findings', () => {
    const selfImport = architectureReport(['src/main/self.ts'], 'src/main/self.ts');
    const other = architectureReport(['src/main/b.ts', 'src/main/a.ts']);
    const findings = architectureFindings({
      summary: {
        violations: [...selfImport.summary.violations, ...other.summary.violations],
      },
    });

    expect(findings.map(stated)).toEqual([
      {
        path: 'src/main/self.ts',
        identity: 'cycle:src/main/self.ts|occurrence:1',
        message: 'Dependency cycle: src/main/self.ts -> src/main/self.ts',
      },
      {
        path: 'src/main/a.ts',
        identity: 'cycle:src/main/a.ts>src/main/b.ts|occurrence:1',
        message: 'Dependency cycle: src/main/a.ts -> src/main/b.ts -> src/main/a.ts',
      },
    ]);
  });
  it.each([undefined, [], [{ name: '' }], [{}], ['src/main/a.ts']].map((cycle) => ({ cycle })))(
    'keeps dependency findings when cycle details are malformed: %j',
    ({ cycle }) => {
      const report = architectureReport(['src/main/a.ts', 'src/main/b.ts']);
      const violation = report.summary.violations[0];
      const findings = architectureFindings({
        summary: {
          violations: [{ ...violation, cycle }, violation],
        },
      });

      expect(findings.map(stated)).toEqual([
        {
          path: 'src/main/a.ts',
          identity: 'target:src/main/b.ts|occurrence:1',
          message: 'src/main/a.ts must not depend on src/main/b.ts',
        },
        {
          path: 'src/main/a.ts',
          identity: 'cycle:src/main/a.ts>src/main/b.ts|occurrence:1',
          message: 'Dependency cycle: src/main/a.ts -> src/main/b.ts -> src/main/a.ts',
        },
      ]);
    },
  );
  it('reports dependencies on modules outside the analyzed snapshot', () => {
    const from = 'src/main/features/greeting/domain/stamp.ts';
    const findings = architectureFindings({
      modules: [
        { source: from, dependencies: [{ resolved: '../libs/shared/clock.ts' }] },
        { source: '../libs/shared/clock.ts', dependencies: [{ resolved: 'fs' }] },
      ],
      summary: {
        violations: [
          {
            type: 'reachability',
            from,
            to: 'fs',
            rule: { name: 'domain-does-not-reach-io-through-shared', severity: 'error' },
            via: [{ name: '../libs/shared/clock.ts' }, { name: 'fs' }],
          },
          {
            from,
            to: '../node_modules/pg/lib/index.js',
            rule: {
              name: 'domain-does-not-import-network-or-database-clients',
              severity: 'error',
            },
          },
        ],
      },
    });
    const cycles = architectureFindings(
      architectureReport(['../libs/a.ts', 'src/main/b.ts'], 'src/main/b.ts'),
    );

    expect(findings.map(statedMessage)).toEqual([
      `${from} must not depend on fs through ../libs/shared/clock.ts`,
      `${from} must not depend on ../node_modules/pg/lib/index.js`,
    ]);
    expect(fieldAt(cycles, 0, 'path')).toBe('src/main/b.ts');
  });
  it.each([['single-command', packageAnalyzers]])(
    'includes all deterministic static checks in the %s analyzer catalog',
    (_dial, analyzers) => {
      expect(
        [...new Set(analyzers.map(({ name }) => name))].toSorted(
          (a, b) => Number(a > b) - Number(a < b),
        ),
      ).toEqual([
        'coding-standards',
        'coupling',
        'coverage',
        'crap',
        'dead-code',
        'dependency-architecture',
        'duplicates',
        'entry-points',
        'eslint-errors',
        'eslint-lint',
        'eslint-logging',
        'eslint-module-effects',
        'mutation',
        'prettier-format',
        'structure',
        'test-console',
        'test-runtime',
        'typescript-typecheck',
      ]);
    },
  );
});
