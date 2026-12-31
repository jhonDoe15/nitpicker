import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import { hostedToolSpawn } from '../host/client/host-tools.mts';
import { engineLint, type EngineLintHooks } from './engine/engine-lint.mts';
import { argumentFileToken } from '../javac/javac-options.mts';
import { TEST_CATEGORIES, lintArguments } from './lint-arguments.mts';
import {
  LINT_CACHE,
  LINT_FINGERPRINT,
  lintFingerprint,
  reusableWarnings,
  type Reuse,
} from './lint-baseline.mts';
import {
  joinedWarnings,
  lintedWarnings,
  relocated,
  hasUnreadWarnings,
  withoutWarnings,
} from './lint-output.mts';
import { posix, stageSources } from '../javac/lint-staging.mts';
import { filesEndingWith, writeLines } from '../../../../shared/filesystem.mts';
import { withoutJvmNoise } from '../../../../shared/messages/jvm/jvm-noise.mts';
import { type LintPlan, lintPlanOf } from '../typed/lint-plan.mts';
import {
  asError,
  fieldOf,
  fieldsOf,
  listOf,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';

type LintRun = {
  readonly reportDir: string;
  readonly baselineRoot?: string | undefined;
  readonly engine: EngineLintHooks;
};
type LintFiles = { readonly report: string; readonly failure: string };
type SourceSet = {
  readonly baselineRoot: string | undefined;
  readonly files: LintFiles;
  readonly engine: EngineLintHooks;
};
type Changed = {
  readonly sources: readonly string[];
  readonly kept: string;
  readonly modular: boolean;
  readonly failure: string;
  readonly engine: EngineLintHooks;
};
type Compiled = { readonly code: unknown; readonly log: string };
type Compile = {
  readonly plan: LintPlan;
  readonly work: string;
  readonly args: readonly string[];
  readonly files: readonly string[];
};
type LintSources = { readonly sources: readonly string[]; readonly modular: boolean };
type Reports = { readonly plan: LintPlan; readonly output: string; readonly fingerprint: string };
type Reused = {
  readonly baselineRoot: string | undefined;
  readonly all: string[];
  readonly fingerprint: string;
};

const MAIN_REPORT = 'javac-lint.txt';
const MAIN_FAILURE = 'javac-lint-failed.txt';
const TEST_REPORT = 'javac-lint-test.txt';
const TEST_FAILURE = 'javac-lint-test-failed.txt';
const TEST_LINT = 'test';
const UNREAD_WARNINGS = 'error: javac printed warnings in a form nitpicker cannot read';
const ENGLISH_OUTPUT = ['-J-Duser.language=en', '-J-Duser.country=US'];
const MODULE_INFO = 'module-info.java';
const MAX_OUTPUT_BYTES = 50 * 1024 * 1024;
const LINT_TIMEOUT_MS = 15 * 60 * 1000;

function inside(directory: string, file: string): boolean {
  const relative = path.relative(directory, file);
  return !(relative.startsWith('..') || path.isAbsolute(relative));
}

function javaFilesIn(directories: readonly string[]): string[] {
  return textsOf(filesEndingWith(directories, '.java'));
}

function compileForLint({ plan, work, args, files }: Compile): Compiled {
  const argumentFile = path.join(work, 'javac.args');
  writeLines(argumentFile, [...args, ...files], (token) => textOf(argumentFileToken(token)));
  const result = (plan.spawn ?? hostedToolSpawn)(
    plan.javac,
    [...ENGLISH_OUTPUT, `@${argumentFile}`],
    { cwd: plan.basedir, encoding: 'utf8', maxBuffer: MAX_OUTPUT_BYTES, timeout: LINT_TIMEOUT_MS },
  );
  const error = fieldOf(result, 'error');
  if (error !== undefined) {
    throw asError(error);
  }
  const output = `${textOf(fieldOf(result, 'stdout'))}${textOf(fieldOf(result, 'stderr'))}`;
  return { code: fieldOf(result, 'status'), log: withoutJvmNoise(output) };
}

function withUnreadWarnings(compiled: Compiled): Compiled {
  return compiled.code === 0 && hasUnreadWarnings(compiled.log)
    ? { code: 1, log: `${UNREAD_WARNINGS}\n${compiled.log}` }
    : compiled;
}

function compiledSources(
  plan: LintPlan,
  { sources, modular }: LintSources,
  work: string,
): Compiled & { staged: string } {
  const staged = path.join(work, 'sources');
  const classes = path.join(work, 'classes');
  mkdirSync(classes, { recursive: true });
  const listed = new Set(plan.sources);
  const stagedTree = stageSources({ root: plan.root, sources, staged });
  const files = [
    ...textsOf(fieldOf(stagedTree, 'files')),
    ...(modular ? javaFilesIn(plan.generatedSources).filter((file) => !listed.has(file)) : []),
  ];
  function compile(lookup: boolean | 'all'): Compiled {
    const args = textsOf(lintArguments(plan, { classes, modular: lookup }));
    return compileForLint({ plan, work, args, files });
  }
  const first = compile(modular);
  const compiled = first.code === 0 || !modular ? first : compile('all');
  return { ...withUnreadWarnings(compiled), staged: textOf(fieldOf(stagedTree, 'root')) };
}

function lintSources(plan: LintPlan, request: LintSources): Compiled {
  const work = plan.workDirectory;
  rmSync(work, { recursive: true, force: true });
  try {
    const result = compiledSources(plan, request, work);
    const context = {
      staged: result.staged,
      from: path.relative(plan.root, plan.basedir),
      to: textOf(posix(path.relative(plan.reportRoot, plan.basedir))),
    };
    const log =
      result.code === 0 ? lintedWarnings(result.log, context) : relocated(result.log, context);
    return { code: result.code, log: textOf(log) };
  } finally {
    removeQuietly(work);
  }
}

function writeReports({ plan, output, fingerprint }: Reports, text: string): void {
  writeFileSync(output, text);
  mkdirSync(plan.cacheDirectory, { recursive: true });
  writeFileSync(path.join(plan.cacheDirectory, LINT_CACHE), text);
  writeFileSync(path.join(plan.cacheDirectory, LINT_FINGERPRINT), fingerprint);
}

function clearReports(plan: LintPlan, files: LintFiles): void {
  const stale = [
    files.report,
    files.failure,
    path.join(plan.cacheDirectory, LINT_CACHE),
    path.join(plan.cacheDirectory, LINT_FINGERPRINT),
  ];
  for (const file of stale) {
    rmSync(file, { force: true });
  }
}

function lintedSources(plan: LintPlan): { moduleInfo: string | undefined; all: string[] } {
  const java = [...new Set(plan.sources)]
    .filter((file) => file.endsWith('.java') && inside(plan.root, file) && existsSync(file))
    .sort((left, right) => left.localeCompare(right));
  const moduleInfo = java.find((file) => path.basename(file) === MODULE_INFO);
  return {
    moduleInfo,
    all: java.filter((file) => file !== moduleInfo && inside(plan.basedir, file)),
  };
}

function reusedWarnings(plan: LintPlan, { baselineRoot, all, fingerprint }: Reused): Reuse {
  function reportPath(file: string): string {
    return textOf(posix(path.relative(plan.reportRoot, file)));
  }
  return reusableWarnings(plan, { baselineRoot, sources: all, fingerprint, reportPath });
}

function reuseOf(
  plan: LintPlan,
  {
    baselineRoot,
    all,
    moduleInfo,
    fingerprint,
  }: Reused & { readonly moduleInfo: string | undefined },
): { sources: string[]; kept: string } {
  const { unchanged, kept } =
    moduleInfo === undefined
      ? reusedWarnings(plan, { baselineRoot, all, fingerprint })
      : { unchanged: new Set(), kept: '' };
  const sources = [
    ...all.filter((file) => !unchanged.has(file)),
    ...(moduleInfo === undefined ? [] : [moduleInfo]),
  ];
  return { sources, kept };
}

function lintChanged(
  reports: Reports,
  { sources, kept, modular, failure, engine: hooks }: Changed,
): void {
  const { plan } = reports;
  const answered = modular ? undefined : engineLint(plan, sources, hooks);
  if (answered !== undefined) {
    if (answered.handed.length === 0) {
      writeReports(reports, kept + answered.warnings);
      return;
    }
    const narrowed = lintSources(plan, { sources: answered.handed, modular });
    if (narrowed.code === 0) {
      const rest = withoutWarnings(narrowed.log, answered.needed);
      writeReports(reports, kept + answered.warnings + rest);
      return;
    }
  }
  const result = lintSources(plan, { sources, modular });
  if (result.code === 0) {
    writeReports(reports, kept + withoutWarnings(result.log, answered?.needed ?? []));
  } else {
    writeFileSync(failure, result.log);
  }
}

function lintSourceSet(plan: LintPlan, { baselineRoot, files, engine }: SourceSet): void {
  clearReports(plan, files);
  const { moduleInfo, all } = lintedSources(plan);
  const fingerprint = textOf(lintFingerprint(plan));
  const { sources, kept } = reuseOf(plan, { baselineRoot, all, moduleInfo, fingerprint });
  const reports = { plan, output: files.report, fingerprint };
  if (sources.length === 0) {
    writeReports(reports, kept);
    return;
  }
  const modular = moduleInfo !== undefined;
  lintChanged(reports, { sources, kept, modular, failure: files.failure, engine });
}

function testPlan(planValue: unknown, set: unknown): LintPlan {
  const { tests: _tests, ...plan } = fieldsOf(planValue);
  const name = textOf(fieldOf(set, 'name'));
  return lintPlanOf({
    ...plan,
    ...fieldsOf(set),
    lintCategories: TEST_CATEGORIES,
    workDirectory: `${textOf(plan['workDirectory'])}-${TEST_LINT}-${name}`,
    cacheDirectory: path.join(textOf(plan['cacheDirectory']), TEST_LINT, name),
  });
}

function joinedInto(target: string, parts: readonly string[]): void {
  rmSync(target, { force: true });
  const written = parts.filter((part) => existsSync(part));
  if (written.length > 0) {
    writeFileSync(target, joinedWarnings(written.map((part) => readFileSync(part, 'utf8'))));
  }
}

function lintTestSets(planValue: unknown, { reportDir, baselineRoot, engine }: LintRun): void {
  const plans = listOf(fieldOf(planValue, 'tests')).map((set) => testPlan(planValue, set));
  const reports = plans.map((plan) => ({
    report: path.join(plan.cacheDirectory, TEST_REPORT),
    failure: path.join(plan.cacheDirectory, TEST_FAILURE),
  }));
  for (const [at, files] of reports.entries()) {
    const plan = plans[at];
    if (plan !== undefined) {
      mkdirSync(plan.cacheDirectory, { recursive: true });
      lintSourceSet(plan, { baselineRoot, files, engine });
    }
  }
  joinedInto(
    path.join(reportDir, TEST_REPORT),
    reports.map(({ report }) => report),
  );
  joinedInto(
    path.join(reportDir, TEST_FAILURE),
    reports.map(({ failure }) => failure),
  );
}

export function runJavacLint(planValue: unknown, run: LintRun): void {
  const { reportDir, baselineRoot, engine } = run;
  const files = {
    report: path.join(reportDir, MAIN_REPORT),
    failure: path.join(reportDir, MAIN_FAILURE),
  };
  lintSourceSet(lintPlanOf(planValue), { baselineRoot, files, engine });
  lintTestSets(planValue, run);
}
