import { readFileSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import {
  createdFilesTracker,
  writeStrykerTsconfig,
} from './quality-areas/runners/stryker/stryker-config.mts';
import { openMutationChecker } from './mutation-checker/survivors/check-survivors.mts';
import { mutationSkipFor } from './quality-areas/runners/skips/mutation-skips.mts';
import { normalizeStructure } from './quality-areas/reporting/repository.mts';
import { normalizeCrap } from './quality-areas/reporting/tests.mts';
import { parseArguments } from './quality-areas/arguments.mts';
import { runQualityAreaReport } from './quality-areas-runner.mts';
import { TROUBLESHOOTING_ANCHORS } from '../../../shared/messages/troubleshooting.mts';
import type { QualityAreaOptions } from './quality-areas/typed/area-types.mts';
import type { CrapEntry } from './quality-areas/typed/reporting.mts';
import type { Finding } from './static-checks/shared.mts';
import { fieldOf, fieldsOf, listOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';

const { temporaryRoot } = useGitFixtures();

function snapshotWith(files: Readonly<Record<string, string>>): string {
  const root = path.join(temporaryRoot('nitpicker-diff-'), 'head');
  writeFiles(root, files);
  return root;
}

function optionsFor(
  kind: string,
  projectRoot: string,
  extra: readonly string[] = [],
): QualityAreaOptions {
  return parseArguments(
    [
      '--analyzer-name',
      kind,
      '--kind',
      kind,
      '--project-root',
      projectRoot,
      '--policy-root',
      PACKAGE_ROOT,
      '--tool-root',
      PACKAGE_ROOT,
      '--snapshot',
      'head',
      ...extra,
    ],
    process.env,
  );
}

async function runKind(
  kind: string,
  projectRoot: string,
  extra?: readonly string[],
): Promise<readonly Finding[]> {
  const { findings } = await runQualityAreaReport(optionsFor(kind, projectRoot, extra));
  return findings;
}

describe('crap runner without a coverage report', () => {
  it('reports a skipped tool error instead of an unknown-coverage finding per function', async () => {
    const projectRoot = snapshotWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'src/main/a.ts': 'export function a(): number {\n  return 1;\n}\n',
      'test/a.test.ts': "import { it } from 'vitest';\nit('x', () => {});\n",
    });

    const findings = await runKind('crap', projectRoot);

    expect(findings).toEqual([
      {
        tool: 'crap',
        rule: 'tests-failed-skipped',
        path: '.',
        identity: 'tests-failed-skipped',
        message: `CRAP did not run: there is no coverage report, because the project tests fail.`,
        classification: 'tool-error',
      },
    ]);
  });
});

describe('areas that do not depend on the project code files', () => {
  it('runs the custom rules area even for a project without code files', async () => {
    const projectRoot = snapshotWith({ 'README.md': 'docs\n' });

    expect(await runKind('custom-rules', projectRoot)).toEqual([]);
  });

  it('has nothing to analyze without code files or without the files an area needs', async () => {
    const empty = snapshotWith({ 'README.md': 'docs\n' });
    const sourcesOnly = snapshotWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'src/main/a.ts': 'export const a = 1;\n',
    });

    expect(await runKind('crap', empty)).toEqual([]);
    expect(await runKind('test-runtime', sourcesOnly)).toEqual([]);
  });

  it('rejects an area it does not know', async () => {
    const options = {
      ...optionsFor('crap', snapshotWith({ 'README.md': 'docs\n' })),
      kind: 'unknown',
    };

    await expect(runQualityAreaReport(options)).rejects.toThrow(
      'Unsupported quality area: unknown',
    );
  });
});

describe('test-console runner without a console report', () => {
  it('says the coverage run left no report instead of blaming the tests', async () => {
    const projectRoot = snapshotWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'src/main/a.ts': 'export function a(): number {\n  return 1;\n}\n',
      'test/a.test.ts': "import { it } from 'vitest';\nit('x', () => {});\n",
    });

    const findings = await runKind('test-console', projectRoot);

    expect(findings).toEqual([
      {
        tool: 'test-console',
        rule: 'test-console-report-missing',
        path: '.',
        identity: 'test-console-report-missing',
        message:
          'Test console output was not checked: the coverage run left no reports/quality/test-console/report.json.',
        classification: 'tool-error',
      },
    ]);
  });
});

describe('coverage runner invoked as a script', () => {
  const originalArguments = process.argv;
  const originalExitCode = process.exitCode;

  afterEach(() => {
    process.argv = originalArguments;
    process.exitCode = originalExitCode;
    vi.restoreAllMocks();
  });

  it('lists the failing tests instead of crashing on module initialization', async () => {
    const projectRoot = snapshotWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'src/main/a.ts': 'export function a(): number {\n  return 1;\n}\n',
      'test/a.test.ts':
        "import { expect, it } from 'vitest';\nimport { a } from '../src/main/a';\nit('returns two', () => {\n  expect(a()).toBe(2);\n});\n",
    });
    symlinkSync(
      path.join(PACKAGE_ROOT, 'node_modules'),
      path.join(projectRoot, 'node_modules'),
      'dir',
    );
    const stdout = vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    const stderr = vi.spyOn(process.stderr, 'write').mockReturnValue(true);
    process.argv = [
      originalArguments[0] ?? '',
      path.join(import.meta.dirname, 'quality-areas-runner.mts'),
      '--analyzer-name',
      'coverage',
      '--kind',
      'coverage',
      '--project-root',
      projectRoot,
      '--policy-root',
      PACKAGE_ROOT,
      '--tool-root',
      PACKAGE_ROOT,
      '--snapshot',
      'head',
    ];
    vi.resetModules();

    await import('./quality-areas-runner.mts');

    expect(stderr).not.toHaveBeenCalled();
    expect(process.exitCode).toBe(originalExitCode);
    const findings = listOf(fieldOf(parseJson(textOf(stdout.mock.calls[0]?.[0])), 'findings'));
    expect(
      findings.map((finding) => ({
        rule: fieldOf(finding, 'rule'),
        classification: fieldOf(finding, 'classification'),
      })),
    ).toEqual([{ rule: 'tests-failed', classification: 'tool-error' }]);
    expect(textOf(fieldOf(findings[0], 'message'))).toMatch(/^[\s\S]*returns two[\s\S]*$/u);
  });
});

describe('structure runner with a base checkout', () => {
  function copy(tail: string): string {
    return [
      'export function total(items: number[], tax: number): number {',
      '  const sum = items.reduce((a, b) => a + b, 0);',
      '  const taxed = sum * (1 + tax);',
      '  const rounded = Math.round(taxed * 100) / 100;',
      `  ${tail}`,
      '}',
      '',
    ].join('\n');
  }
  function files(cart: string): Record<string, string> {
    return {
      'package.json': '{"name":"p","type":"module"}\n',
      'src/cart/total.ts': copy(cart),
      'src/checkout/total.ts': copy('return rounded;'),
    };
  }

  it('reports the edit of one of two near-identical copies against the base side', async () => {
    const baseRoot = snapshotWith(files('return rounded;'));
    const headRoot = snapshotWith(files('return Math.max(rounded, 0);'));

    const findings = await runKind('structure', headRoot, ['--baseline-root', baseRoot]);

    expect(
      findings
        .filter(({ rule }) => rule === 'sibling-copy-edit')
        .map(({ path: file, identity }) => [file, identity]),
    ).toEqual([['src/cart/total.ts', 'sibling-copy:total']]);
  });

  it('reports nothing without a base checkout', async () => {
    const headRoot = snapshotWith(files('return Math.max(rounded, 0);'));

    const findings = await runKind('structure', headRoot);

    expect(findings.filter(({ rule }) => rule === 'sibling-copy-edit')).toEqual([]);
  });
});

describe('coverage run in a project that configures its own reporters', () => {
  it('writes the test report where nitpicker reads it', async () => {
    const projectRoot = snapshotWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'vitest.config.ts':
        "export default { test: { reporters: [['json', { outputFile: 'mine.json' }]], outputFile: { json: 'mine.json' } } };\n",
      'src/main/a.ts': 'export function a(): number {\n  return 1;\n}\n',
      'test/a.test.ts':
        "import { expect, it } from 'vitest';\nimport { a } from '../src/main/a';\nit('returns one', () => {\n  expect(a()).toBe(1);\n});\n",
    });
    symlinkSync(
      path.join(PACKAGE_ROOT, 'node_modules'),
      path.join(projectRoot, 'node_modules'),
      'dir',
    );

    const findings = await runKind('coverage', projectRoot);

    expect(findings.filter(({ classification }) => classification === 'tool-error')).toEqual([]);
  });
});

describe('structure limit messages', () => {
  function violations(metrics: Readonly<Record<string, number>>): string[] {
    return normalizeStructure(
      {
        functions: [
          { source: 'src/a.ts', function: 'big', start: 1, end: 90, sourceHash: 'h', ...metrics },
        ],
      },
      'structure',
    )
      .filter(({ classification }) => classification === 'enforceable')
      .map(({ message }) => message);
  }

  it('tells the author nested functions count and where to move them', () => {
    expect(violations({ lines: 60 })).toEqual([
      'big has 60 lines; limit is 50. Nested functions count: move inner functions to module level, passing what they close over as one object. If this is intended, add {"rule":"function-lines-limit","paths":["src/a.ts"],"function":"big","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });

  it('tells the author how to split a function with too many statements', () => {
    expect(violations({ statements: 16 })).toEqual([
      'big has 16 statements; limit is 15. Split by responsibility and name each part for what it checks or does. If this is intended, add {"rule":"function-statements-limit","paths":["src/a.ts"],"function":"big","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });
});

describe('numbering of functions that share a name', () => {
  function site(start: number, sourceHash: string): CrapEntry {
    return {
      source: 'src/a.ts',
      function: 'handler',
      start,
      end: start + 1,
      lines: { start, end: start + 1 },
      sourceHash,
      complexity: 1,
      crap: 30,
    };
  }
  function identities(starts: readonly (readonly [number, string])[]): string[] {
    return normalizeCrap({ functions: starts.map(([start, hash]) => site(start, hash)) }, 'crap')
      .filter(({ classification }) => classification === 'enforceable')
      .map(({ identity }) => identity);
  }
  function structureIdentities(starts: readonly (readonly [number, string])[]): string[] {
    return normalizeStructure(
      {
        functions: starts.map(([start, hash]) => ({
          source: 'src/a.ts',
          function: 'handler',
          start,
          end: start + 1,
          sourceHash: hash,
          parameters: 9,
        })),
      },
      'structure',
    )
      .filter(({ classification }) => classification === 'enforceable')
      .map(({ identity }) => identity);
  }

  it('keeps the identity of a CRAP finding when a function of the same name is added above it', () => {
    expect(identities([[20, 'b']])).toEqual(['function:handler:occurrence:1:source:b']);
    expect(
      identities([
        [5, 'a'],
        [20, 'b'],
      ]),
    ).toEqual(['function:handler:occurrence:1:source:a', 'function:handler:occurrence:1:source:b']);
  });

  it('keeps the identity of a structure finding when a function of the same name is added above it', () => {
    expect(structureIdentities([[20, 'b']])).toEqual(['function:handler:occurrence:1:source:b']);
    expect(
      structureIdentities([
        [5, 'a'],
        [20, 'b'],
      ]),
    ).toEqual(['function:handler:occurrence:1:source:a', 'function:handler:occurrence:1:source:b']);
  });
});

describe('mutation testing that cannot start', () => {
  it('says the change does not type-check instead of repeating the Stryker initialization error', () => {
    const strykerMessage =
      "Error: An error occurred during initialization of the \"typescript\" checker. Inner error: Error: Typescript error(s) found in dry run compilation: test/billing.test.ts(60,57): error TS2365: Operator '+' cannot be applied to types 'Share' and 'number'.";

    expect(mutationSkipFor(strykerMessage)).toEqual({
      rule: 'typecheck-failed-skipped',
      message:
        'mutation skipped: the project does not type-check under the mutation checker configuration (see differential typescript-typecheck findings)',
    });
  });

  it('says the tests fail when the initial test run fails', () => {
    const strykerMessage =
      'Error: There were failed tests in the initial test run. Fix the tests first.';

    expect(mutationSkipFor(strykerMessage)).toEqual({
      rule: 'tests-failed-skipped',
      message: 'mutation skipped: tests fail (see coverage findings)',
    });
  });

  it('names the base commit when the base snapshot cannot start mutation', () => {
    const strykerMessage =
      "Error: Typescript error(s) found in dry run compilation: error TS2688: Cannot find type definition file for 'node'.";

    expect(mutationSkipFor(strykerMessage, 'base')).toEqual({
      rule: 'typecheck-failed-skipped',
      message:
        'mutation skipped: the base commit does not type-check, so its mutants cannot be compared. Fix the base first; a missing @types/node is the usual cause.',
      anchor: TROUBLESHOOTING_ANCHORS.baseDoesNotTypeCheck,
    });
  });

  it('says the base commit fails its own tests when the base snapshot cannot start mutation', () => {
    const strykerMessage =
      'Error: There were failed tests in the initial test run. Fix the tests first.';

    expect(mutationSkipFor(strykerMessage, 'base')).toEqual({
      rule: 'tests-failed-skipped',
      message:
        'mutation skipped: the base commit fails its own tests, so its mutants are unknown there.',
      anchor: TROUBLESHOOTING_ANCHORS.baseTestsFail,
    });
  });

  it('leaves any other Stryker failure to be reported as it is', () => {
    expect(mutationSkipFor('Error: Stryker crashed')).toBeUndefined();
  });
});

function strictFlags({
  skipLibCheck,
  strict,
  noImplicitReturns,
  noFallthroughCasesInSwitch,
  noUncheckedIndexedAccess,
}: Readonly<Record<string, unknown>>): Readonly<Record<string, unknown>> {
  return {
    skipLibCheck,
    strict,
    noImplicitReturns,
    noFallthroughCasesInSwitch,
    noUncheckedIndexedAccess,
  };
}

describe.each([
  { engine: 'native', native: true },
  { engine: 'project', native: false },
])('mutation type-check config with the $engine engine', ({ engine, native }) => {
  const projectTsconfig = (added: object = {}) =>
    `${JSON.stringify({
      compilerOptions: {
        target: 'ES2022',
        module: 'ESNext',
        moduleResolution: 'Bundler',
        lib: ['ES2022'],
        types: [],
        ...added,
      },
      include: ['src'],
    })}\n`;
  async function stryker(
    projectRoot: string,
  ): Promise<{ config: unknown; baselineErrors: boolean; native: boolean }> {
    const options = optionsFor('mutation', projectRoot);
    const tsconfig = writeStrykerTsconfig(options, {
      sourceRelativePath: 'tsconfig.stryker.json',
      createdFiles: createdFilesTracker(),
    });
    const prepared = await openMutationChecker({ options, tsconfig, engine });
    await prepared.checker.close();
    return {
      config: parseJson(readFileSync(prepared.tsconfigPath, 'utf8')),
      baselineErrors: prepared.baselineErrors,
      native: prepared.native,
    };
  }

  it('adds the policy compiler options, without one only TypeScript 7 knows, when the project type-checks', async () => {
    const projectRoot = snapshotWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'tsconfig.json': projectTsconfig({ checkers: 4 }),
      'src/first.ts': 'export const first = (rows: string[]): string | undefined => rows[0];\n',
    });

    const prepared = await stryker(projectRoot);
    expect(prepared.baselineErrors).toBe(false);
    expect(prepared.native).toBe(native);
    expect(fieldOf(fieldOf(prepared.config, 'compilerOptions'), 'checkers')).toBeUndefined();
    expect(strictFlags(fieldsOf(fieldOf(prepared.config, 'compilerOptions')))).toEqual({
      skipLibCheck: true,
      strict: true,
      noImplicitReturns: true,
      noFallthroughCasesInSwitch: true,
      noUncheckedIndexedAccess: true,
    });
  });

  it('keeps the project options when the project does not type-check with them yet', async () => {
    const projectRoot = snapshotWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'tsconfig.json': projectTsconfig(),
      'src/first.ts': 'export const first = (rows: string[]): string => rows[0].toUpperCase();\n',
    });

    await expect(stryker(projectRoot)).resolves.toEqual({
      config: {
        extends: './tsconfig.json',
        compilerOptions: { isolatedDeclarations: false, noCheck: false, skipLibCheck: true },
      },
      baselineErrors: false,
      native,
    });
  });

  it('selects baseline-aware checking when errors remain with the project compiler options', async () => {
    const projectRoot = snapshotWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'tsconfig.json': projectTsconfig(),
      'src/first.ts': "export const legacy: number = 'oops';\n",
    });
    await expect(stryker(projectRoot)).resolves.toEqual({
      config: {
        extends: './tsconfig.json',
        compilerOptions: { isolatedDeclarations: false, noCheck: false, skipLibCheck: true },
      },
      baselineErrors: true,
      native,
    });
  });
});
