import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { compareText } from '../../../../shared/paths/path-order.mts';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { HEAD_POLICY_ENV } from '../../../../shared/head-policy.mts';
import { applyFindingExceptions } from '../../../../shared/exceptions/finding-exceptions.mts';
import type { Finding } from '../static-checks/shared.mts';
import { parseArguments } from '../quality-areas/arguments.mts';
import { normalizeCoverage, normalizeCrap } from '../quality-areas/reporting/tests.mts';
import { normalizeStructure } from '../quality-areas/reporting/repository.mts';
import { runQualityAreaReport } from '../quality-areas-runner.mts';

const roots: string[] = [];
const originalPolicy = process.env[HEAD_POLICY_ENV];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
  if (originalPolicy === undefined) {
    Reflect.deleteProperty(process.env, HEAD_POLICY_ENV);
  } else {
    process.env[HEAD_POLICY_ENV] = originalPolicy;
  }
});

const WIDE =
  'export function wide(a: number, b: number, c: number, d: number): number {\n  return a + b + c + d;\n}\n';
const NARROW = 'export function narrow(a: number): number {\n  return a;\n}\n';

function project(source: string) {
  const parent = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-diff-')));
  roots.push(parent);
  const root = path.join(parent, 'head');
  mkdirSync(path.join(root, 'src/main'), { recursive: true });
  writeFileSync(path.join(root, 'package.json'), '{"name":"p","type":"module"}\n');
  writeFileSync(path.join(root, 'src/main/a.ts'), source);
  return { root, parent };
}

type Files = { root: string; parent: string };

async function areaFindings(
  { root, parent }: Files,
  exceptions: readonly Record<string, unknown>[],
  kind = 'structure',
) {
  const policyFile = path.join(parent, 'policy.json');
  writeFileSync(policyFile, JSON.stringify({ exceptions }));
  process.env[HEAD_POLICY_ENV] = policyFile;
  const { findings } = await runQualityAreaReport(
    parseArguments(
      [
        '--analyzer-name',
        kind,
        '--kind',
        kind,
        '--project-root',
        root,
        '--policy-root',
        PACKAGE_ROOT,
        '--tool-root',
        PACKAGE_ROOT,
        '--snapshot',
        'head',
      ],
      process.env,
    ),
  );
  return findings;
}

const WIDE_ARGUMENTS = 'a: number, b: number, c: number, d: number';
const SAME_NAMES = [
  `class Store {\n  save(${WIDE_ARGUMENTS}): number {\n    return a + b + c + d;\n  }\n}`,
  `class Other {\n  save(${WIDE_ARGUMENTS}): number {\n    return a + b + c + d;\n  }\n}`,
  `function save(${WIDE_ARGUMENTS}): number {\n  return a + b + c + d;\n}`,
  `const handlers = {\n  onSave: (${WIDE_ARGUMENTS}): number => a + b + c + d,\n};`,
  `function run(callback: unknown): void {\n  [1].forEach((${WIDE_ARGUMENTS}) => callback);\n}`,
  `[1].forEach((${WIDE_ARGUMENTS}) => a);`,
  'export { Store, Other, save, handlers, run };',
  '',
].join('\n');

function failures(findings: readonly Finding[]): Finding[] {
  return findings.filter(({ classification }) => classification === 'enforceable');
}

const ROUTE =
  'If this is intended, add {"rule":"function-parameters-limit","paths":["src/main/a.ts"],"function":"wide","reason":"..."} to "exceptions" in nitpicker.config.json.';

describe('exceptions for structure findings in the TypeScript analyzers', () => {
  const entry = {
    rule: 'function-parameters-limit',
    paths: ['src/main/a.ts'],
    function: 'wide',
    reason: 'A reviewed reason.',
  };

  it('names the route in the message and drops the finding once the exception is configured', async () => {
    const files = project(WIDE);

    const before = failures(await areaFindings(files, []));
    const after = failures(await areaFindings(files, [entry]));

    expect(before.map(({ rule, message }) => [rule, message])).toEqual([
      ['function-parameters-limit', `wide has 4 parameters; limit is 3. ${ROUTE}`],
    ]);
    expect(after).toEqual([]);
  });

  it('lifts a path-wide entry without a function, and nothing for another function or path', async () => {
    const files = project(WIDE);
    const kept = [['function-parameters-limit', `wide has 4 parameters; limit is 3. ${ROUTE}`]];
    const summary = (found: Finding[]) => found.map(({ rule, message }) => [rule, message]);

    expect(failures(await areaFindings(files, [{ ...entry, function: undefined }]))).toEqual([]);
    expect(summary(failures(await areaFindings(files, [{ ...entry, function: 'other' }])))).toEqual(
      kept,
    );
    expect(
      summary(failures(await areaFindings(files, [{ ...entry, paths: ['src/main/b.ts'] }]))),
    ).toEqual(kept);
    expect(failures(await areaFindings(project(NARROW), []))).toEqual([]);
  });

  it('lifts a function by the qualified name its message prints and no other function of the file', async () => {
    const files = project(SAME_NAMES);
    const lifts = async (functionName: string) =>
      failures(await areaFindings(files, [{ ...entry, function: functionName }])).map(
        ({ symbol }) => symbol,
      );

    expect(failures(await areaFindings(files, [])).map(({ symbol }) => symbol)).toEqual([
      'Store.save',
      'Other.save',
      'save',
      'handlers.onSave',
      'run.<anonymous>',
      '<anonymous>',
    ]);
    expect(await lifts('save')).toEqual([
      'Store.save',
      'Other.save',
      'handlers.onSave',
      'run.<anonymous>',
      '<anonymous>',
    ]);
    expect(await lifts('Store.save')).toEqual([
      'Other.save',
      'save',
      'handlers.onSave',
      'run.<anonymous>',
      '<anonymous>',
    ]);
    expect(await lifts('run.<anonymous>')).toEqual([
      'Store.save',
      'Other.save',
      'save',
      'handlers.onSave',
      '<anonymous>',
    ]);
  });
});

const DUPLICATE_BODY = Array.from(
  { length: 12 },
  (_, index) => `  total += value * ${String(index + 2)} + ${String(index)};\n`,
).join('');
function duplicateSource(name: string): string {
  return `export function ${name}(value: number): number {\n  let total = 0;\n${DUPLICATE_BODY}  return total;\n}\n`;
}

function duplicateProject() {
  const files = project(duplicateSource('first'));
  writeFileSync(path.join(files.root, 'src/main/b.ts'), duplicateSource('second'));
  return files;
}

function deadCodeProject() {
  const files = project('export const used = 1;\nexport const unused = 2;\n');
  writeFileSync(
    path.join(files.root, 'src/main/main.ts'),
    "import { used } from './a.js';\n\nconsole.log(used);\n",
  );
  writeFileSync(path.join(files.root, 'src/main/orphan.ts'), 'export const orphan = 3;\n');
  return files;
}

describe('exceptions for duplicate and dead-code findings in the TypeScript analyzers', () => {
  const lift = (rule: string, file: string) => ({
    rule,
    paths: [file],
    reason: 'A reviewed reason.',
  });

  it('names the exclude route of a duplicate and drops it once the exception is configured', async () => {
    const files = duplicateProject();

    const before = failures(await areaFindings(files, [], 'duplicates'));
    const after = failures(
      await areaFindings(files, [lift('duplicate-clone', 'src/main/a.ts')], 'duplicates'),
    );

    expect(before.map(({ rule, path: file, message }) => [rule, file, message])).toEqual([
      [
        'duplicate-clone',
        'src/main/a.ts',
        'This code repeats src/main/b.ts:1 (16 lines). Keep one copy and call it from both places. If the repetition is intended, add src/main/a.ts or src/main/b.ts to "exclude" in nitpicker.config.json.',
      ],
    ]);
    expect(after).toEqual([]);
  });

  it('names the route of each dead-code finding and drops the one an exception names', async () => {
    const files = deadCodeProject();

    const before = failures(await areaFindings(files, [], 'dead-code'));
    const after = failures(
      await areaFindings(
        files,
        [lift('files', 'src/main/orphan.ts'), lift('exports', 'src/main/a.ts')],
        'dead-code',
      ),
    );

    expect(
      before
        .map(({ rule, path: file, message }) => [rule, file, message])
        .toSorted(([left = ''], [right = '']) => compareText(left, right)),
    ).toEqual([
      [
        'exports',
        'src/main/a.ts',
        'Export unused is never imported. Remove `export`, or the declaration if nothing uses it. If this is intended, add {"rule":"exports","paths":["src/main/a.ts"],"name":"unused","reason":"..."} to "exceptions" in nitpicker.config.json.',
      ],
      [
        'files',
        'src/main/orphan.ts',
        'Unused file: src/main/orphan.ts. Nothing imports it. Delete it, or import it where it is needed. A file loaded by its path at run time needs an entry in `layout.entryPoints`. If this is intended, add {"rule":"files","paths":["src/main/orphan.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
      ],
    ]);
    expect(after).toEqual([]);
    expect(
      failures(await areaFindings(files, [lift('files', 'src/main/orphan.ts')], 'dead-code')).map(
        ({ rule }) => rule,
      ),
    ).toEqual(['exports']);
  });

  it('keeps an export that a Gradle script calls by name', async () => {
    const files = deadCodeProject();
    writeFileSync(
      path.join(files.root, 'build.gradle'),
      "nodeCalls.run(file('src/main/a.ts'), 'unused', [])\n",
    );

    const kept = failures(await areaFindings(files, [], 'dead-code'));

    expect(kept.map(({ rule }) => rule)).toEqual(['files']);
  });

  it('lifts an unused export by its name and no other declaration of the file', async () => {
    const files = deadCodeProject();
    const named = (name: string) => ({ ...lift('exports', 'src/main/a.ts'), name });
    const exportsOf = async (name: string) =>
      failures(await areaFindings(files, [named(name)], 'dead-code'))
        .filter(({ rule }) => rule === 'exports')
        .map(({ symbol }) => symbol);

    expect(await exportsOf('unused')).toEqual([]);
    expect(await exportsOf('used')).toEqual(['unused']);
  });
});

describe('exceptions for CRAP and coverage findings in the TypeScript analyzers', () => {
  const crapReport = {
    functions: [
      {
        source: 'src/main/a.ts',
        function: 'risky',
        lines: { start: 1, end: 5 },
        complexity: 6,
        sourceHash: 'h',
        crap: 20,
      },
    ],
  };
  const coverage = {
    '/p/src/main/a.ts': {
      fnMap: {
        0: { name: 'risky', loc: { start: { line: 1 }, end: { line: 9 } } },
        1: { name: '(anonymous_1)', loc: { start: { line: 3 }, end: { line: 4 } } },
      },
      branchMap: { 0: { loc: { start: { line: 3 } } } },
      b: { 0: [1, 0] },
      branchSourceHashes: { 0: 'k' },
      branchFunctions: { 0: 'risky' },
    },
  };

  it('lifts a CRAP finding by function name', () => {
    const findings = failures(normalizeCrap(crapReport, 'crap'));
    const entry = { rule: 'crap-score-limit', paths: ['src/main/**'], function: 'risky' };

    expect(findings.map(({ message }) => message)).toEqual([
      'risky has CRAP 20.00; score must be below 9. Test its uncovered branches, or split a branchy part into its own function. If this is intended, add {"rule":"crap-score-limit","paths":["src/main/a.ts"],"function":"risky","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
    expect(applyFindingExceptions(findings, [entry])).toEqual([]);
  });

  it('names the enclosing named function of an uncovered branch and lifts it by that name', () => {
    const findings = failures(
      normalizeCoverage(coverage, 'coverage', { projectRoot: '/p', testCount: undefined }),
    );
    const entry = { rule: 'changed-branch-coverage', paths: ['src/main/a.ts'], function: 'risky' };

    expect(findings.map(({ symbol, message }) => [symbol, message])).toEqual([
      [
        'risky',
        'Branch coverage is 50.00%; minimum is 95%. Add a test for each outcome it misses. If this is intended, add {"rule":"changed-branch-coverage","paths":["src/main/a.ts"],"function":"risky","reason":"..."} to "exceptions" in nitpicker.config.json.',
      ],
    ]);
    expect(applyFindingExceptions(findings, [entry])).toEqual([]);
    expect(applyFindingExceptions(findings, [{ ...entry, function: 'safe' }])).toEqual(findings);
  });

  it('points a branch outside every named function at exclude', () => {
    const outside = {
      '/p/src/main/a.ts': { ...coverage['/p/src/main/a.ts'], branchFunctions: {} },
    };

    expect(
      failures(
        normalizeCoverage(outside, 'coverage', { projectRoot: '/p', testCount: undefined }),
      ).map(({ message }) => message),
    ).toEqual([
      'Branch coverage is 50.00%; minimum is 95%. Add a test for each outcome it misses. To accept the file, add it to "exclude" in nitpicker.config.json.',
    ]);
  });

  it('names the route in the normalized structure findings', () => {
    expect(
      failures(
        normalizeStructure(
          { functions: [{ source: 'src/a.ts', function: 'f', parameters: 4, sourceHash: 'h' }] },
          'structure',
        ),
      ).map(({ message }) => message),
    ).toEqual([
      'f has 4 parameters; limit is 3. If this is intended, add {"rule":"function-parameters-limit","paths":["src/a.ts"],"function":"f","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });
});
