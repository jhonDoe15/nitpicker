import { describe, expect, it } from 'vitest';
import { fieldAt } from '../../../../../scripts/json/fields.mts';
import {
  fakeEslintCliPath,
  comparisonOptions,
  fixtureAnalyzer,
  useEslintFixtures,
  recordedEslintAnalyzer,
  policyFiles,
  sourceWithDebugger,
} from './test-support/eslint-fixtures.mts';
import type { ReportEntry } from '../../../../../shared/values/findings.mts';
import { runQualityDiff } from '../../../comparison/run-diff.mts';
import { renameFile, writeFiles } from '../../../git/test-support/fixture-files.mts';
import { commit } from '../../../git/test-support/git-repository.mts';

const { createRepository } = useEslintFixtures();

const countAnchor: unknown = expect.stringMatching(/^count:/u);

function withoutPlaces(findings: readonly ReportEntry[]): ReportEntry[] {
  return findings.map(({ enclosingFunction: _place, ...finding }) => finding);
}

async function reportAfterEdit({
  policy,
  path,
  before,
  after,
  analyzer,
}: {
  readonly policy: Record<string, string>;
  readonly path: string;
  readonly before: readonly string[];
  readonly after: readonly string[];
  readonly analyzer: ReturnType<typeof fixtureAnalyzer>;
}) {
  const repository = createRepository({ ...policy, [path]: before.join('\n') });
  writeFiles(repository.root, { [path]: after.join('\n') });
  commit(repository.root, `edit ${path}`);
  const report = await runQualityDiff(comparisonOptions(repository, [analyzer]));
  expect(report.toolErrors).toEqual([]);
  return report;
}

const POLICY_FINDINGS = [
  {
    tool: 'eslint-errors',
    rule: 'no-empty-function',
    path: 'src/main/source.ts',
    identity: 'message:unexpected|node:Block|syntax:b9613f54f8a5551f75d1f89b|occurrence:1',
    message:
      'Unexpected empty function \'empty\'. If this is intended, add {"rule":"no-empty-function","paths":["src/main/source.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    exception: { rule: 'no-empty-function', paths: ['src/main/source.ts'], reason: '...' },
    exceptionList: 'exceptions',
    classification: 'enforceable',
    symbol: 'empty',
    location: { line: 2, column: 25 },
    anchor: { key: countAnchor },
    ratchet: { key: 'count:unexpected', value: 1, existingCodeOnly: true },
  },
  {
    tool: 'eslint-lint',
    rule: 'no-debugger',
    path: 'src/main/source.ts',
    identity: 'message:unexpected|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
    message:
      'Unexpected \'debugger\' statement. If this is intended, add {"rule":"no-debugger","paths":["src/main/source.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    exception: { rule: 'no-debugger', paths: ['src/main/source.ts'], reason: '...' },
    exceptionList: 'exceptions',
    classification: 'enforceable',
    location: { line: 1, column: 1 },
  },
  {
    tool: 'eslint-lint',
    rule: 'no-debugger',
    path: 'src/main/source.ts',
    identity: 'message:unexpected|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
    message:
      'Unexpected \'debugger\' statement. If this is intended, add {"rule":"no-debugger","paths":["src/main/source.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    exception: { rule: 'no-debugger', paths: ['src/main/source.ts'], reason: '...' },
    exceptionList: 'exceptions',
    classification: 'enforceable',
    symbol: 'unreachable',
    location: { line: 6, column: 3 },
    anchor: { key: countAnchor },
    ratchet: { key: 'count:unexpected', value: 1, existingCodeOnly: true },
  },
  {
    tool: 'eslint-logging',
    rule: 'no-console',
    path: 'src/main/source.ts',
    identity:
      'message:unexpected|node:PropertyAccessExpression|syntax:7910e9715a78625d1a53c5b7|occurrence:1',
    message:
      'Unexpected console statement. If this is intended, add {"rule":"no-console","paths":["src/main/source.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    exception: { rule: 'no-console', paths: ['src/main/source.ts'], reason: '...' },
    exceptionList: 'exceptions',
    classification: 'enforceable',
    location: { line: 3, column: 1 },
  },
  {
    tool: 'eslint-module-effects',
    rule: 'no-unreachable',
    path: 'src/main/source.ts',
    identity:
      'message:unreachableCode|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
    message:
      'Unreachable code. If this is intended, add {"rule":"no-unreachable","paths":["src/main/source.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    exception: { rule: 'no-unreachable', paths: ['src/main/source.ts'], reason: '...' },
    exceptionList: 'exceptions',
    classification: 'enforceable',
    symbol: 'unreachable',
    location: { line: 6, column: 3 },
    anchor: { key: countAnchor },
    ratchet: { key: 'count:unreachableCode', value: 1, existingCodeOnly: true },
  },
];

const POLICY_CONFIGS = [
  ['eslint-lint', undefined],
  ['eslint-errors', 'languages/typescript/preset/eslint-config/policies/errors.config.mjs'],
  ['eslint-logging', 'languages/typescript/preset/eslint-config/policies/logging.config.mjs'],
  [
    'eslint-module-effects',
    'languages/typescript/preset/eslint-config/policies/module-effects.config.mjs',
  ],
] as const;

describe('ESLint finding comparison', () => {
  it('preserves unchanged, line-moved, and renamed findings while separating added and resolved findings', async () => {
    const repository = createRepository({
      ...policyFiles(),
      'src/main/stable.ts': sourceWithDebugger('stable'),
      'src/main/resolved.ts': sourceWithDebugger('resolved'),
      'src/main/moved.ts': sourceWithDebugger('moved'),
      'src/main/old-name.ts': sourceWithDebugger('renamed'),
    });

    writeFiles(repository.root, {
      'src/main/resolved.ts': 'export function resolved() {}\n',
      'src/main/moved.ts': `const unrelated = true;\nvoid unrelated;\n\n${sourceWithDebugger('moved')}`,
      'src/main/added.ts': sourceWithDebugger('added'),
    });
    renameFile(repository.root, 'src/main/old-name.ts', 'src/main/new-name.ts');
    commit(repository.root, 'change ESLint findings');

    const report = await runQualityDiff(
      comparisonOptions(repository, [recordedEslintAnalyzer('eslint-lint')]),
    );

    expect(report.toolErrors).toEqual([]);
    expect(fieldAt(report.summary, 'overallStatus')).toBe('completed');
    expect(fieldAt(report.summary, 'renamedPaths')).toBe(1);
    expect(withoutPlaces(report.newFindings)).toEqual([
      {
        tool: 'eslint-lint',
        rule: 'no-debugger',
        path: 'src/main/added.ts',
        identity:
          'message:unexpected|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
        message:
          'Unexpected \'debugger\' statement. If this is intended, add {"rule":"no-debugger","paths":["src/main/added.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        exception: { rule: 'no-debugger', paths: ['src/main/added.ts'], reason: '...' },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'added',
        location: { line: 2, column: 3 },
        anchor: { key: countAnchor },
        ratchet: { key: 'count:unexpected', value: 1, existingCodeOnly: true },
      },
    ]);
    expect(report.resolvedFindings).toEqual([
      {
        tool: 'eslint-lint',
        rule: 'no-debugger',
        path: 'src/main/resolved.ts',
        identity:
          'message:unexpected|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
        message:
          'Unexpected \'debugger\' statement. If this is intended, add {"rule":"no-debugger","paths":["src/main/resolved.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        exception: { rule: 'no-debugger', paths: ['src/main/resolved.ts'], reason: '...' },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'resolved',
        location: { line: 2, column: 3 },
        anchor: { key: countAnchor },
        ratchet: { key: 'count:unexpected', value: 1, existingCodeOnly: true },
      },
    ]);
    expect(report.unchangedFindings).toHaveLength(3);
    expect(report.unchangedFindings).toEqual([
      {
        tool: 'eslint-lint',
        rule: 'no-debugger',
        path: 'src/main/moved.ts',
        identity:
          'message:unexpected|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
        message:
          'Unexpected \'debugger\' statement. If this is intended, add {"rule":"no-debugger","paths":["src/main/moved.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        exception: { rule: 'no-debugger', paths: ['src/main/moved.ts'], reason: '...' },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'moved',
        location: { line: 5, column: 3 },
        anchor: { key: countAnchor },
        ratchet: { key: 'count:unexpected', value: 1, existingCodeOnly: true },
      },
      {
        tool: 'eslint-lint',
        rule: 'no-debugger',
        path: 'src/main/new-name.ts',
        identity:
          'message:unexpected|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
        message:
          'Unexpected \'debugger\' statement. If this is intended, add {"rule":"no-debugger","paths":["src/main/new-name.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        exception: { rule: 'no-debugger', paths: ['src/main/new-name.ts'], reason: '...' },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'renamed',
        location: { line: 2, column: 3 },
        anchor: { key: countAnchor },
        ratchet: { key: 'count:unexpected', value: 1, existingCodeOnly: true },
      },
      {
        tool: 'eslint-lint',
        rule: 'no-debugger',
        path: 'src/main/stable.ts',
        identity:
          'message:unexpected|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
        message:
          'Unexpected \'debugger\' statement. If this is intended, add {"rule":"no-debugger","paths":["src/main/stable.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        exception: { rule: 'no-debugger', paths: ['src/main/stable.ts'], reason: '...' },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'stable',
        location: { line: 2, column: 3 },
        anchor: { key: countAnchor },
        ratchet: { key: 'count:unexpected', value: 1, existingCodeOnly: true },
      },
    ]);
  });
  it.each(POLICY_CONFIGS)(
    'runs the %s command policy through the shared report pipeline',
    async (name, config) => {
      const repository = createRepository({
        ...policyFiles(),
        'src/main/source.ts': 'export const clean = true;\n',
      });
      writeFiles(repository.root, {
        'src/main/source.ts': [
          'debugger;',
          'export function empty() {}',
          "console.log('fixture');",
          'export function unreachable() {',
          '  return;',
          '  debugger;',
          '}',
          '',
        ].join('\n'),
      });
      commit(repository.root, 'add policy findings');

      const report = await runQualityDiff(
        comparisonOptions(repository, [recordedEslintAnalyzer(name, config)]),
      );

      expect(report.toolErrors).toEqual([]);
      expect(fieldAt(report.summary, 'overallStatus')).toBe('completed');
      expect(withoutPlaces(report.newFindings)).toEqual(
        POLICY_FINDINGS.filter(({ tool }) => tool === name),
      );
    },
  );
  it('uses semantic occurrence order for repeated identical findings', async () => {
    const report = await reportAfterEdit({
      policy: policyFiles(),
      path: 'src/main/repeated.ts',
      before: ['export function repeated() {', '  debugger;', '  debugger;', '}', ''],
      after: [
        'const unrelated = true;',
        'void unrelated;',
        '',
        'export function repeated() {',
        '  debugger;',
        '  debugger;',
        '  debugger;',
        '}',
        '',
      ],
      analyzer: recordedEslintAnalyzer('eslint-lint'),
    });

    expect(report.unchangedFindings).toHaveLength(2);
    expect(withoutPlaces(report.newFindings)).toEqual([
      {
        tool: 'eslint-lint',
        rule: 'no-debugger',
        path: 'src/main/repeated.ts',
        identity:
          'message:unexpected|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:3',
        message:
          'Unexpected \'debugger\' statement. If this is intended, add {"rule":"no-debugger","paths":["src/main/repeated.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        exception: { rule: 'no-debugger', paths: ['src/main/repeated.ts'], reason: '...' },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'repeated',
        location: { line: 7, column: 3 },
        anchor: { key: countAnchor },
        ratchet: { key: 'count:unexpected', value: 3, existingCodeOnly: true },
      },
    ]);
  });
  it('preserves a finding when formatting adds trailing commas', async () => {
    const scheduler = ['class ManagedScheduler {', '  constructor(_options) {}', '}'];
    const report = await reportAfterEdit({
      policy: policyFiles({ lintRule: 'no-new' }),
      path: 'src/main/source.ts',
      before: [...scheduler, 'new ManagedScheduler({ enabled: true });', ''],
      after: [...scheduler, 'new ManagedScheduler({', '  enabled: true,', '});', ''],
      analyzer: fixtureAnalyzer('eslint-lint'),
    });

    expect(report.newFindings).toEqual([]);
    expect(report.resolvedFindings).toEqual([]);
    expect(report.unchangedFindings).toEqual([
      {
        tool: 'eslint-lint',
        rule: 'no-new',
        path: 'src/main/source.ts',
        identity:
          'message:noNewStatement|node:NewExpression|syntax:87fa148e84eadc58aa9b382c|occurrence:1',
        message:
          'Do not use \'new\' for side effects. If this is intended, add {"rule":"no-new","paths":["src/main/source.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        exception: { rule: 'no-new', paths: ['src/main/source.ts'], reason: '...' },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        location: { line: 4, column: 1 },
      },
    ]);
  });
  it('normalizes unused disable directives from ESLint JSON', async () => {
    const repository = createRepository({
      ...policyFiles(),
      'src/main/source.ts': [
        '// eslint-disable-next-line no-console',
        "console.log('fixture');",
        '',
      ].join('\n'),
    });
    writeFiles(repository.root, { 'head.txt': 'head\n' });
    commit(repository.root, 'create head');

    const report = await runQualityDiff(
      comparisonOptions(repository, [recordedEslintAnalyzer('eslint-lint')]),
    );

    expect(report.toolErrors).toEqual([]);
    expect(report.unchangedFindings).toEqual([
      {
        tool: 'eslint-lint',
        rule: 'eslint/unused-disable-directive',
        path: 'src/main/source.ts',
        identity:
          "message:Unused eslint-disable directive (no problems were reported from 'no-console').|node:Comment|syntax:d78e0da7309463e11508db15|occurrence:1",
        message: "Unused eslint-disable directive (no problems were reported from 'no-console').",
        classification: 'enforceable',
        location: { line: 1, column: 1 },
      },
    ]);
  });
  it('applies the head ESLint policy to both snapshots', async () => {
    const repository = createRepository({
      ...policyFiles({ lintRule: 'no-debugger' }),
      'src/main/source.ts': "debugger;\nconsole.log('fixture');\n",
    });
    writeFiles(repository.root, policyFiles({ lintRule: 'no-console', withTypedProject: true }));
    commit(repository.root, 'change ESLint policy');

    const report = await runQualityDiff(
      comparisonOptions(repository, [
        fixtureAnalyzer('eslint-lint', 'eslint.config.mjs', {
          policyFiles: ['tsconfig.quality.json'],
        }),
      ]),
    );

    expect(report.toolErrors).toEqual([]);
    expect(report.newFindings).toEqual([]);
    expect(report.resolvedFindings).toEqual([]);
    expect(report.unchangedFindings).toEqual([
      {
        tool: 'eslint-lint',
        rule: 'no-console',
        path: 'src/main/source.ts',
        identity:
          'message:unexpected|node:PropertyAccessExpression|syntax:7910e9715a78625d1a53c5b7|occurrence:1',
        message:
          'Unexpected console statement. If this is intended, add {"rule":"no-console","paths":["src/main/source.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        exception: { rule: 'no-console', paths: ['src/main/source.ts'], reason: '...' },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        location: { line: 2, column: 1 },
      },
    ]);
  });
  it('accepts ESLint exit 1 only with valid JSON findings', async () => {
    const repository = createRepository({
      ...policyFiles(),
      'src/main/source.ts': 'export const source = true;\n',
    });
    writeFiles(repository.root, { 'head.txt': 'head\n' });
    commit(repository.root, 'create head');

    const report = await runQualityDiff(
      comparisonOptions(repository, [
        fixtureAnalyzer('eslint-lint', 'eslint.config.mjs', {
          eslintCliPath: fakeEslintCliPath,
        }),
      ]),
    );

    expect(fieldAt(report.summary, 'overallStatus')).toBe('completed');
    expect(report.unchangedFindings).toHaveLength(1);
    expect(report.toolErrors).toEqual([]);
  });
});
