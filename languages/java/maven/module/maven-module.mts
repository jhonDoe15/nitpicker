import path from 'node:path';
import { runFormat } from '../format/maven-format.mts';
import { runCheckstyle, runPmd, runSpotbugs } from '../maven-lint.mts';
import { archunitMatcher } from '../maven-tests.mts';
import { withDeclaredSpring, withFeatureFolders } from '../spring/arch-rules-gate.mts';
import { moduleManifest, usesReactor, writeManifest } from '../manifest/maven-manifest.mts';
import { ownSourceRoots } from '../../adapters/red-base/tests-failed.mts';
import { runErrorProne } from '../errorprone/maven-errorprone.mts';
import { type KotlinAnalysis, analyzeKotlinModule } from '../kotlin/kotlin-module.mts';
import { KOTLIN_REASON } from '../../builds/spotbugs/results/spotbugs-engine-notice.mts';
import type { ToolTask } from '../parallel/concurrent-tools.mts';
import { type ModuleAnalysis, runAnalyses, type Together } from '../parallel/module-analyses.mts';
import { runJdeps, runStructure } from '../parallel/module-metrics.mts';
import { runModuleChecks, runModuleCoverage } from '../parallel/module-tasks.mts';
import {
  type EngineFamiliesOptions,
  engineFamiliesOn,
  runEngineFamilies,
} from '../parallel/families/engine-families.mts';
import { type CoverageRun, jacocoExecFiles, readTestRuns } from '../quick/maven-test-phase.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import {
  MAVEN_REPORT_DIRECTORY,
  type Classpaths,
  type MavenModule,
  type ResolvedClasspaths,
} from '../typed/maven-values.mts';
import type { MavenRun } from '../typed/maven-build-types.mts';
import type { GuardProject, JavaStyle, ModuleTools, SpawnSettings } from '../typed/module-run.mts';
import type { KotlinOptions, ToolClasspaths } from '../typed/kotlin-types.mts';
import type { PinnedTools } from '../../catalog/java-build.mts';
import type { PitHistory } from '../../builds/pit-history/pit-history.mts';
import type { JavaEnvironment } from '../../adapters/typed/java-values.mts';

type ModuleRequest = SpawnSettings & {
  readonly projectRoot: string;
  readonly module: MavenModule;
  readonly classpaths: ResolvedClasspaths;
  readonly tools: ToolClasspaths;
  readonly configs: unknown;
  readonly pinned: PinnedTools;
  readonly environment: JavaEnvironment;
  readonly style: JavaStyle;
  readonly project: GuardProject;
  readonly kotlinOptions: KotlinOptions | undefined;
  readonly spring: unknown;
  readonly featureFolders: unknown;
  readonly springRoles: string | undefined;
  readonly springRules: string | undefined;
  readonly since: number;
  readonly retriesPass: boolean;
  readonly quick: boolean;
  readonly testsSkipped: boolean;
  readonly mutationOff: boolean;
  readonly mutationScope: unknown;
  readonly pitHistory: PitHistory;
  readonly pitDeadline: number | undefined;
};
type SourceRun = ModuleRequest &
  Together & {
    readonly reportDir: string;
    readonly springArch: boolean;
    readonly coverage: Pick<CoverageRun, 'testsRan'> | undefined;
  };
type Kotlin = Omit<KotlinAnalysis<MavenModule>, 'manifest'>;
type FamilyTasks = Omit<EngineFamiliesOptions, 'spawn'> & { readonly together: boolean };
type SpotbugsRun = Pick<ModuleTools, 'reportDir' | 'tools' | 'configs' | 'timeoutMs'> & {
  readonly kotlin: Pick<Kotlin, 'spotbugsModule' | 'auxClasspath'>;
  readonly classpaths: Pick<Classpaths, 'mainCompile'>;
  readonly projectRoot: string;
  readonly environment: JavaEnvironment;
};

const LINT_URL = checkoutModuleUrl(new URL('../maven-lint.mjs', import.meta.url)).href;
const FORMAT_URL = checkoutModuleUrl(new URL('../format/maven-format.mjs', import.meta.url)).href;
const ERRORPRONE_URL = checkoutModuleUrl(
  new URL('../errorprone/maven-errorprone.mjs', import.meta.url),
).href;
const METRICS_URL = checkoutModuleUrl(
  new URL('../parallel/module-metrics.mjs', import.meta.url),
).href;
const FAMILIES_URL = checkoutModuleUrl(
  new URL('../parallel/families/engine-families.mjs', import.meta.url),
).href;
const TASKS_URL = checkoutModuleUrl(new URL('../parallel/module-tasks.mjs', import.meta.url)).href;

function sourceTask<Options extends SpawnSettings>(
  tool: (options: Options) => void,
  url: string,
  options: Options,
): ToolTask {
  return {
    run: ({ spawn }) => {
      tool({ ...options, spawn });
    },
    url,
    name: tool.name,
    options: { ...options },
  };
}

function insideBuild(entries: readonly string[], root: string): string[] {
  const base = path.resolve(root);
  return entries.filter((entry) => path.resolve(entry).startsWith(`${base}${path.sep}`));
}

export function familyTasks({ together, ...families }: FamilyTasks): ToolTask[] {
  return together
    ? [sourceTask(runEngineFamilies, FAMILIES_URL, families)]
    : [
        sourceTask(runErrorProne, ERRORPRONE_URL, families.errorProne),
        sourceTask(runPmd, LINT_URL, families.pmd),
        sourceTask(runCheckstyle, LINT_URL, families.checkstyle),
        sourceTask(runStructure, METRICS_URL, families.structure),
      ];
}

export function spotbugsTask({
  kotlin: { spotbugsModule, auxClasspath },
  classpaths,
  projectRoot,
  environment,
  ...run
}: SpotbugsRun): ToolTask {
  const beside =
    auxClasspath === undefined
      ? {
          auxClasspath: insideBuild(classpaths.mainCompile, projectRoot),
          engine: { compileClasspath: classpaths.mainCompile, environment },
        }
      : { auxClasspath, leftBecause: KOTLIN_REASON };
  return sourceTask(runSpotbugs, LINT_URL, { ...run, module: spotbugsModule, ...beside });
}

function coverageTasks(run: SourceRun, base: ModuleTools, module: MavenModule): ToolTask[] {
  const { coverage, classpaths, since, projectRoot, mutationScope, mutationOff } = run;
  return coverage === undefined
    ? []
    : [
        sourceTask(runModuleCoverage, TASKS_URL, {
          ...{ ...base, module, classpaths, since, ...coverage },
          ...{ projectRoot, mutationScope, mutationOff },
          history: run.pitHistory,
          pitDeadline: run.pitDeadline,
          archunitIncludes: run.module.archunitIncludes,
        }),
      ];
}

function sourceTools(run: SourceRun, { coverageModule, ...kotlin }: Kotlin): ToolTask[] {
  const { module, reportDir, tools, configs, timeoutMs, environment, classpaths, pinned } = run;
  const { style, projectRoot, project, springArch, springRoles, springRules } = run;
  const base = { module, reportDir, tools, configs, timeoutMs, environment };
  const checks = {
    ...{ ...base, classpaths, pinned, project },
    ...{ springArch, springRoles, coverageModule },
  };
  const together = engineFamiliesOn(environment);
  const families = familyTasks({
    together,
    structure: base,
    checkstyle: { ...base, pinned, style },
    checks,
    errorProne: { ...base, classpaths, besideModules: run.besideModules },
    pmd: {
      ...{ ...base, classpaths, springRules },
      spring: run.spring === true,
      reactor: usesReactor(classpaths),
    },
  });
  return [
    ...coverageTasks(run, base, coverageModule),
    ...families,
    spotbugsTask({ ...base, kotlin, classpaths, projectRoot }),
    sourceTask(runModuleChecks, TASKS_URL, { ...checks, engineFamilies: together }),
    sourceTask(runFormat, FORMAT_URL, {
      ...base,
      javaStyle: style.javaStyle,
      formatterFlags: style.formatterFlags,
      formatterVersion: style.formatterVersion,
    }),
    sourceTask(runJdeps, METRICS_URL, base),
  ];
}

type ModuleFailure = NonNullable<ReturnType<typeof readTestRuns>['failure']> & {
  readonly roots: string[];
};

export function staleOutputs(module: MavenModule): string[] {
  return [
    path.join(module.basedir, MAVEN_REPORT_DIRECTORY),
    ...jacocoExecFiles(module).filter((file) =>
      file.startsWith(`${module.buildDirectory}${path.sep}`),
    ),
  ];
}

function moduleAnalysis(request: ModuleRequest & Together): ModuleAnalysis<ModuleFailure> {
  const { module, classpaths, pinned, quick, testsSkipped } = request;
  const reportDir = path.join(module.basedir, MAVEN_REPORT_DIRECTORY);
  const isArchunit = archunitMatcher(module.archunitIncludes);
  const manifest = withFeatureFolders(
    withDeclaredSpring(moduleManifest({ module, classpaths, pinned }), request.spring),
    request.featureFolders,
  );
  const { failure, testsRan } = readTestRuns({
    ...request,
    reportDir,
    isArchunit,
    testRuntime: classpaths.testRuntime,
  });
  const kotlin = analyzeKotlinModule({ ...request, reportDir, options: request.kotlinOptions });
  const tasks = sourceTools(
    {
      ...request,
      reportDir,
      spring: manifest['spring'],
      springArch: manifest['springArch'] === true,
      coverage: failure === undefined && !testsSkipped && !quick ? { testsRan } : undefined,
    },
    kotlin,
  );
  const written = { ...manifest, ...kotlin.manifest };
  const stored =
    quick && module.kotlin === undefined && Object.keys(kotlin.manifest).length === 0
      ? { ...request, reportDir }
      : undefined;
  return {
    tasks,
    stored,
    finish: () => {
      writeManifest({
        reportDir,
        manifest: written,
        testsFailed: failure !== undefined || testsSkipped,
      });
      return failure === undefined ? undefined : { ...failure, roots: ownSourceRoots(written) };
    },
  };
}

export function analyzeModules(
  requests: readonly ModuleRequest[],
  run: Pick<MavenRun, 'quick' | 'spawn'>,
): ModuleFailure[] {
  return runAnalyses(
    requests.map((request) => (together) => moduleAnalysis({ ...request, ...together })),
    run,
  );
}
