import { execFileSync, spawnSync } from 'node:child_process';
import { readdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { containedPath } from '../../core/fix/tool-steps/paths/contained-path.mts';
import { recordedResults } from './check-steps.mts';
import { ENGINE_WARNINGS_CHECK, buildsTheEngine } from './engine-warnings.mts';
import { TOOL_RUN_CEILING_MS } from '../../shared/processes/deadlines.mts';
import { whenInvoked } from '../../shared/entry/when-invoked.mjs';

const DEFAULT_BASE = 'origin/integration';
const OUTPUT = 'reports/coverage-check';
const RESULTS = `${OUTPUT}/results`;
const MEASURED = /^(?:core|shared|languages|scripts)\/.*\.[cm]?[jt]s$/u;
const UNMEASURED = /\.d\.[cm]?ts$|\/fixtures\//u;
const TEST_FILE = /\.test\.[cm]?[jt]s$/u;
const GENERATED_FILE_CHECKS = [
  ['scripts/reference/gen-rules.mjs', '--data'],
  ['scripts/reference/gen-rules.mjs', '--check'],
  ['scripts/gen-checks.mts', '--check'],
];
const PACKED =
  /^(?:(?:package|CHANGELOG)\.(?:json|md)$|(?:core|shared|languages|spec|scripts\/typescript)\/|docs\/agents-snippet\.md$)/u;
const PACK_CHECK = [
  'node_modules/vitest/vitest.mjs',
  'run',
  '--config',
  'vitest.config.mts',
  'core/pack-contents.test.mts',
];
const GIT_TIMEOUT_MS = 60_000;

export type CoverageCheckEffects = {
  readonly changed: (base: string) => readonly string[];
  readonly filesIn: (folder: string) => readonly string[];
  readonly clear: (folder: string) => void;
  readonly passes: (args: readonly string[], environment: NodeJS.ProcessEnv) => boolean;
  readonly stderr: { write(text: string): unknown };
};

function testsBeside(
  sources: readonly string[],
  filesIn: CoverageCheckEffects['filesIn'],
): string[] {
  const folders = new Set(sources.map((source) => path.posix.dirname(source)));
  return [...folders].flatMap((folder) =>
    filesIn(folder)
      .filter((name) => TEST_FILE.test(name))
      .map((name) => `${folder}/${name}`),
  );
}

function vitestArguments(filters: readonly string[], options: readonly string[]): string[] {
  return [
    'node_modules/vitest/vitest.mjs',
    'run',
    '--config',
    'vitest.config.mts',
    ...filters,
    '--passWithNoTests',
    ...options,
  ];
}

function testArguments(sources: readonly string[], tests: readonly string[]): string[] {
  if (sources.length === 0) {
    return vitestArguments(tests, []);
  }
  return vitestArguments(tests.length > 0 ? tests : sources, [
    ...sources.map((source) => `--coverage.include=${source}`),
    ...recordedResults(RESULTS),
  ]);
}

function gateArguments(base: string): string[] {
  return [
    'core/cli.mts',
    '--base',
    base,
    '--analyzer',
    'coverage',
    '--analyzer',
    'crap',
    '--output',
    `${OUTPUT}/report`,
  ];
}

function upfrontProblem(
  environment: NodeJS.ProcessEnv,
  passes: CoverageCheckEffects['passes'],
  changed: () => readonly string[],
): string | undefined {
  const stale = GENERATED_FILE_CHECKS.filter((args) => !passes(args, environment));
  if (stale.length > 0) {
    return 'generated files are out of date';
  }
  const files = changed();
  if (files.some(buildsTheEngine) && !passes(ENGINE_WARNINGS_CHECK, environment)) {
    return 'the engine does not build without warnings';
  }
  const packed = files.some((file) => PACKED.test(file) && !TEST_FILE.test(file));
  return packed && !passes(PACK_CHECK, environment)
    ? 'the npm package contents test did not pass'
    : undefined;
}

export function coverageCheckExitCode(
  [base = DEFAULT_BASE, ...moreTests]: readonly string[],
  environment: NodeJS.ProcessEnv,
  effects: CoverageCheckEffects,
): number {
  const { changed, passes, stderr } = effects;
  const problem = upfrontProblem(environment, passes, () => changed(base));
  if (problem !== undefined) {
    stderr.write(`coverage check failed: ${problem}\n`);
    return 1;
  }
  const files = changed(base).filter((file) => MEASURED.test(file) && !UNMEASURED.test(file));
  if (files.length === 0) {
    stderr.write(
      'coverage check: no TypeScript or JavaScript code changed, no coverage was judged\n',
    );
    return 0;
  }
  return testedExitCode({ base, files, moreTests, environment }, effects);
}

function testedExitCode(
  {
    base,
    files,
    moreTests,
    environment,
  }: {
    readonly base: string;
    readonly files: readonly string[];
    readonly moreTests: readonly string[];
    readonly environment: NodeJS.ProcessEnv;
  },
  { filesIn, clear, passes, stderr }: CoverageCheckEffects,
): number {
  const sources = files.filter((file) => !TEST_FILE.test(file));
  const changedTests = files.filter((file) => TEST_FILE.test(file));
  const tests = [...new Set([...testsBeside(sources, filesIn), ...changedTests, ...moreTests])];
  clear(OUTPUT);
  if (!passes(testArguments(sources, tests), environment)) {
    stderr.write('coverage check failed: the tests did not pass\n');
    return 1;
  }
  return judgedExitCode({ base, sources, environment, passes, stderr });
}

function judgedExitCode({
  base,
  sources,
  environment,
  passes,
  stderr,
}: {
  readonly base: string;
  readonly sources: readonly string[];
  readonly environment: NodeJS.ProcessEnv;
  readonly passes: CoverageCheckEffects['passes'];
  readonly stderr: CoverageCheckEffects['stderr'];
}): number {
  if (sources.length === 0) {
    stderr.write('coverage check: only tests changed, they passed and no coverage was judged\n');
    return 0;
  }
  if (passes(gateArguments(base), { ...environment, NITPICKER_TEST_RESULTS: RESULTS })) {
    return 0;
  }
  stderr.write(
    'coverage check failed: add tests beside the reported code, or name the test files that reach it\n',
  );
  return 1;
}

export function checkoutEffects(
  root: string,
  stderr: CoverageCheckEffects['stderr'],
): CoverageCheckEffects {
  function git(...args: string[]): string[] {
    const out = execFileSync('git', args, {
      cwd: root,
      encoding: 'utf8',
      timeout: GIT_TIMEOUT_MS,
    });
    return out.split('\0').filter(Boolean);
  }
  function changed(base: string): string[] {
    const mergeBase = execFileSync('git', ['merge-base', base, 'HEAD'], {
      cwd: root,
      encoding: 'utf8',
      timeout: GIT_TIMEOUT_MS,
    }).trim();
    return [
      ...git('diff', '--name-only', '--no-renames', '--diff-filter=d', '-z', mergeBase),
      ...git('ls-files', '--others', '--exclude-standard', '-z'),
    ];
  }
  return {
    changed,
    filesIn: (folder) => readdirSync(containedPath(root, folder)),
    clear: (folder) => {
      rmSync(containedPath(root, folder), { recursive: true, force: true });
    },
    passes: (args, environment) =>
      spawnSync(process.execPath, args, {
        cwd: root,
        stdio: 'inherit',
        timeout: TOOL_RUN_CEILING_MS,
        env: environment,
      }).status === 0,
    stderr,
  };
}

whenInvoked(import.meta.url, (args) => {
  const root = path.resolve(import.meta.dirname, '../..');
  process.exitCode = coverageCheckExitCode(
    args,
    process.env,
    checkoutEffects(root, process.stderr),
  );
});
