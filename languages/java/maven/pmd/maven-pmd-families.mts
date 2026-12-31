import { javaCommand } from '../maven-command.mts';
import { appendFileSync, existsSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineLaunch } from '../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../shared/engine/module/module-launch.mts';
import {
  runStepsTogether,
  type EngineSteps,
} from '../../../../shared/engine/module/engine-steps.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { once } from '../../../../shared/values/caching/memoized.mts';
import { writeRulesets } from '../../adapters/tool-config/pmd-wrappers.mts';
import { NITPICKER_RULESET } from '../../adapters/tool-config/layer-files.mts';
import { PMD_LOG } from '../../adapters/reporting/sarif/processing/pmd-rule-crashes.mts';
import { type JavaSpawn } from '../../adapters/typed/java-values.mts';
import {
  customRulesSteps,
  type CustomRulesPlan,
} from '../../builds/custom-rules/custom-rules-engine.mts';
import { pmdSteps } from '../../builds/rulesets/engine/pmd-engine.mts';
import { withoutEngineReports } from '../../builds/rulesets/engine/report/engine-reports.mts';
import type { PmdEnginePlan } from '../../builds/rulesets/engine/pmd-engine.mts';
import { pmdSafeRulesets } from '../../builds/rulesets/engine/safe/pmd-safe.mts';
import { writeGuardRulesets } from '../../builds/rulesets/pmd-rulesets.mts';
import { guardCompiler } from '../errorprone/maven-compiler.mts';
import { lintedRoots } from '../generated/walked-roots.mts';
import { EMPTY_SARIF } from '../results/empty-sarif.mts';
import { pmdChoiceOf } from '../../adapters/tool-config/tool-config-choices.mts';
import { javaFiles } from '../lint/java-files.mts';
import { type SourceModule, compilerOf } from '../compile-sets/compiler-types.mts';
import { jdkHome } from '../programs/jdk-home.mts';
import { runJava } from '../programs/java-command.mts';
import type { ToolClasspaths } from '../typed/kotlin-types.mts';
import { mainClassFolders, testClassFolders } from '../compile-sets/answered-sets.mts';
import type { Classpaths } from '../typed/maven-values.mts';

type PmdOptions = {
  readonly reportDir: string;
  readonly tools: ToolClasspaths;
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
  readonly module: SourceModule & { readonly buildDirectory?: string };
  readonly classpaths: Pick<Classpaths, 'mainCompile' | 'mainRuntime' | 'testCompile'>;
  readonly configs: unknown;
  readonly spring: boolean;
  readonly springRules?: string | undefined;
  readonly reactor: boolean;
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
};

type Files = { readonly aux: string; readonly dirs: string[]; readonly report: string };
type Written = {
  readonly rulesets: string[];
  readonly project: string[];
  readonly overlaid: string[];
};
type Prepared = {
  readonly files: Files;
  readonly written: Written;
  readonly engine:
    | {
        readonly pmd: PmdEnginePlan;
        readonly custom: CustomRulesPlan;
        readonly environment: Readonly<Record<string, string | undefined>>;
      }
    | undefined;
};

/** The two families of a module's PMD run: the project's Java custom rules, and PMD with its engine pass. */
export type PmdFamilies = readonly [EngineSteps<void>, EngineSteps<void>];

const SUPPRESS_MARKER = 'NITPICKER-NO-INLINE-SUPPRESSION';
const PMD_JAVA_JAR = /(^|[\\/])pmd-java-[^\\/]*\.jar$/u;
const SPRING_DATA_JAR = /(^|[\\/])spring-data-(commons|jpa)-[^\\/]*\.jar$/u;

function writeAuxClasspath({
  module,
  reportDir,
  classpaths,
}: Pick<PmdOptions, 'module' | 'reportDir' | 'classpaths'>): string {
  const file = path.join(reportDir, 'pmd-aux-classpath.txt');
  const entries = new Set([
    ...classpaths.mainCompile,
    ...classpaths.testCompile,
    ...mainClassFolders(module),
    ...testClassFolders(module),
  ]);
  writeFileSync(file, '');
  let separator = '';
  for (const entry of entries) {
    if (existsSync(entry)) {
      appendFileSync(file, `${separator}${entry}`);
      separator = '\n';
    }
  }
  return file;
}

function pmdRulesets(
  context: Pick<
    PmdOptions,
    'module' | 'reportDir' | 'configs' | 'spring' | 'springRules' | 'reactor' | 'classpaths'
  >,
): Written {
  const { module, reportDir, classpaths, configs } = context;
  const springData =
    classpaths.mainCompile.length === 0 ||
    classpaths.mainCompile.some((entry) => SPRING_DATA_JAR.test(entry));
  const { mainRuleset, testsRuleset, layers } = writeRulesets({
    ...context,
    configs: { pmd: pmdChoiceOf(configs) },
    springData,
  });
  const project = layers.project === undefined ? [] : [layers.project];
  return {
    project,
    overlaid: layers.overlaid,
    rulesets: [
      layers.nitpicker ?? NITPICKER_RULESET,
      ...project,
      testsRuleset,
      mainRuleset,
      ...writeGuardRulesets({
        reportDir,
        testDirectories: lintedRoots(module, module.testSourceRoots, configs),
        compiler: guardCompiler(compilerOf(module.compiler)),
      }),
    ],
  };
}

function enginePlans(options: PmdOptions, written: Written, files: Files) {
  const { module, configs, reportDir, tools, environment } = options;
  if (environment === undefined) {
    return undefined;
  }
  const main = lintedRoots(module, module.sourceRoots, configs);
  const pmd = tools['pmd'] ?? [];
  const javaHome = jdkHome(environment);
  return {
    pmd: {
      reportDir,
      rulesets: written.rulesets,
      project: written.project,
      overlaid: written.overlaid,
      pmdClasspath: pmd,
      sources: files.dirs,
      auxClasspath: files.aux,
      pmdJar: pmd.find((entry) => PMD_JAVA_JAR.test(entry)) ?? '',
      javaHome,
      suppressMarker: SUPPRESS_MARKER,
      mainSources: main.filter((root) => existsSync(root)),
      mainClasspath: options.classpaths.mainRuntime,
    },
    custom: { reportDir, sources: files.dirs, auxClasspath: files.aux, javaHome },
    environment,
  };
}

function pmdArguments(files: Files, rulesets: readonly string[]) {
  return [
    'check',
    '--no-cache',
    '--no-progress',
    '--format',
    'sarif',
    '--report-file',
    files.report,
    '--rulesets',
    rulesets.join(','),
    '--aux-classpath',
    `file:${files.aux}`,
    '--suppress-marker',
    SUPPRESS_MARKER,
    '--dir',
    files.dirs.join(','),
  ];
}

function prepared(options: PmdOptions): Prepared | undefined {
  const { module, reportDir, classpaths, configs } = options;
  const report = path.join(reportDir, 'pmd.sarif');
  const linted = lintedRoots(
    module,
    [...module.sourceRoots, ...module.testSourceRoots],
    configs,
  ).filter((root) => existsSync(root));
  if (javaFiles(linted).length === 0) {
    withoutEngineReports(reportDir);
    rmSync(path.join(reportDir, PMD_LOG), { force: true });
    writeFileSync(report, EMPTY_SARIF);
    return undefined;
  }
  const files = { aux: writeAuxClasspath({ module, reportDir, classpaths }), dirs: linted, report };
  const written = pmdRulesets(options);
  return { files, written, engine: enginePlans(options, written, files) };
}

function* customFamily(setup: () => Prepared | undefined): EngineSteps<void> {
  const engine = setup()?.engine;
  if (engine !== undefined) {
    yield* customRulesSteps(engine.custom, engine.environment);
  }
}

function* rulesetsToRun(options: PmdOptions, ready: Prepared): EngineSteps<readonly string[]> {
  const { engine, written } = ready;
  if (engine !== undefined) {
    return yield* pmdSteps(engine.pmd, engine.environment);
  }
  withoutEngineReports(options.reportDir);
  return pmdSafeRulesets(written.rulesets, options.reportDir);
}

function runPmdJava(
  options: PmdOptions,
  files: Prepared['files'],
  rulesets: readonly string[],
): void {
  const { reportDir, module, tools, environment, spawn, timeoutMs } = options;
  if (rulesets.length === 0) {
    writeFileSync(files.report, EMPTY_SARIF);
    writeFileSync(path.join(reportDir, PMD_LOG), '');
    return;
  }
  const result = runJava({
    java: javaCommand('java', environment),
    tool: 'PMD',
    classpath: tools['pmd'],
    mainClass: 'net.sourceforge.pmd.cli.PmdCli',
    args: pmdArguments(files, rulesets),
    cwd: module.basedir,
    accept: () => existsSync(files.report),
    spawn,
    timeoutMs,
  });
  writeFileSync(path.join(reportDir, PMD_LOG), textOf(fieldOf(result, 'stderr')));
}

function* pmdFamily(options: PmdOptions, setup: () => Prepared | undefined): EngineSteps<void> {
  const ready = setup();
  if (ready !== undefined) {
    runPmdJava(options, ready.files, yield* rulesetsToRun(options, ready));
  }
}

/**
 * PMD on a module as two families that share their setup: the project's Java custom rules, whose engine call goes
 * beside PMD's (see `runStepsTogether`), and PMD, which writes its rulesets after the engine pass and then runs
 * PMD itself on what the engine left.
 */
export function pmdFamilies(options: PmdOptions): PmdFamilies {
  const setup = once(() => prepared(options));
  return [customFamily(setup), pmdFamily(options, setup)];
}

export function runPmd(options: PmdOptions): void {
  const failure = runStepsTogether(pmdFamilies(options), {
    launch: moduleLaunch(engineLaunch({}, 'detached')),
  }).find(({ ok }) => !ok);
  if (failure !== undefined && !failure.ok) {
    throw failure.error;
  }
}
