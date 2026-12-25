import path from 'node:path';
import { readOptions } from '../options/java-read-options.mts';
import { toolConfigChoices } from '../tool-config/tool-config-choices.mts';
import { readJavaFindings } from '../reporting/java-reports.mts';
import { readNotAffected } from '../gradle-reports/report-modules.mts';
import { runMavenPreset } from '../../maven/maven-build.mts';
import { failedModuleFindings } from '../../maven/reactor/failed-modules.mts';
import { MAVEN_REPORT_DIRECTORY } from '../../maven/typed/maven-values.mts';
import { detectJavaBuild } from '../../catalog/java-build.mts';
import { mavenReportProjects, mergedRoots } from '../../builds/java-modules.mts';
import { reportModuleProjects } from '../../builds/project-wide.mts';
import { startAfterBuild } from '../../builds/reuse-ahead/after-build/after-build.mts';
import { readModuleReport } from './module-report.mts';
import { resolveKotlinRun } from '../kotlin/kotlin-run.mts';
import { type failingTestsUnlessStopped, withRootSourceRoots } from '../red-base/tests-failed.mts';
import { gradleDesignModules } from '../design/design-modules.mts';
import { findingsOf } from '../typed/java-values.mts';
import { startSpringFindings } from '../reporting/spring-config/spring-config-findings.mts';
import { startParts } from './after-build/started-parts.mts';
import type { JavaReport, JavaRunOptions } from '../typed/java-run-options.mts';
import { fieldOf, optionalText } from '../../../../shared/values/readers.mts';
import { stopReuseAhead } from '../../builds/reuse-ahead/reuse-ahead.mts';
import {
  planGradleReview,
  startGradleReuse,
  startMavenReuse,
  startMavenReview,
} from '../../builds/reuse-ahead/reuse-start.mts';
import {
  type FailedToolTasks,
  failedToolRecord,
  keptModuleFindings,
  skippedModuleFindings,
} from '../gradle-wrapper/partial/failed-tool-tasks.mts';
import { checkedModules, isWholeBuild, missesModules } from './checked-modules.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import { startGradleIndex } from '../../builds/build-index/gradle-index.mts';
import { INDEX_REPORT } from '../../builds/build-index/index-run.mts';
import { settledByIndex } from '../../builds/build-index/settle.mts';
import { buildIndexFindings } from '../../builds/build-index/rows/index-rows.mts';
import { once } from '../../builds/effects/effects-engine.mts';
import { startGradleEffects } from '../../builds/effects/gradle-effects.mts';
import { withReportBase } from './report-base/report-base.mts';
import { javaEngineFailures, javaRunNotes } from '../../builds/paths/outside-roots.mts';
import { engineSettingOf } from '../../../../shared/engine/setting/engine-setting.mts';
import { withEngineNoticesSync } from '../../../../shared/engine/notices/notice-scope.mts';
import { withFrozenListings } from '../../../../shared/project-files/scope/frozen-checks.mts';
import { testsFailuresOrStopped } from './gradle-run/gradle-preset.mts';

type FinishedGradle = {
  readonly reportBase: string;
  readonly plannedReview: string | undefined;
  readonly kotlinRun: unknown;
  readonly failedTools: FailedToolTasks;
  readonly testsFailures: ReturnType<typeof failingTestsUnlessStopped>;
};

function reportsAfterGradleExited(
  projectRoot: string,
  options: JavaRunOptions,
  { reportBase, plannedReview, kotlinRun, failedTools, testsFailures }: FinishedGradle,
): JavaReport {
  const preset = options.policy?.preset ?? 'java';
  const report = checkedModules(failedTools, { reportBase, preset, projectRoot });
  const reportRoots = report.modules.map((module) => module.reportRoot);
  const joinEffects = startGradleEffects(reportRoots, { environment: options.environment ?? {} });
  const joinIndex = startGradleIndex(reportBase, options.environment ?? runnerEnvironment());
  const awaitEffects = once(() => {
    joinEffects();
    joinIndex();
  });
  try {
    startGradleReuse(projectRoot, report, { policy: options.policy, planned: plannedReview });
    const { modules, manifest } = report;
    const unseenModules = missesModules(report, failedTools, projectRoot);
    const { run, joins } = startParts(projectRoot, options, {
      reportRoot: reportBase,
      manifest,
      projects: reportModuleProjects(modules, 'root'),
      unseenModules,
    });
    const readingOptions = readOptions(options.policy);
    const spring = { manifest, options: readingOptions, modules };
    const springFindings = startSpringFindings(projectRoot, spring, run);
    const design = startAfterBuild(
      'gradle-design',
      { projectRoot, policy: options.policy, modules: gradleDesignModules(report), reportBase },
      run,
    );
    const buildIndex = path.join(reportBase, INDEX_REPORT);
    const read = readJavaFindings(projectRoot, {
      ...readingOptions,
      ...joins,
      springFindings,
      formatAdvice: fieldOf(kotlinRun, 'advice'),
      reportBase,
      report,
      completeBuild: isWholeBuild(report, failedTools, projectRoot),
      unseenModules,
      awaitEffects,
      buildIndex,
    });
    const index = { projectRoot, report: buildIndex };
    return {
      findings: [
        ...settledByIndex(findingsOf(read.findings), index),
        ...buildIndexFindings(index),
        ...findingsOf(design()),
        ...keptModuleFindings(report.modules, failedTools),
        ...javaEngineFailures(report.modules),
        ...skippedModuleFindings(report.skipped, failedTools),
      ],
      imports: read.imports,
      testsFailures: withRootSourceRoots(testsFailures, report.modules),
      notAffected: readNotAffected(reportBase),
      runNotes: javaRunNotes(report.modules, projectRoot),
    };
  } finally {
    awaitEffects();
  }
}

function gradleFindings(
  projectRoot: string,
  options: JavaRunOptions,
  reportBase: string,
): JavaReport {
  const kotlinRun = resolveKotlinRun(projectRoot, options.policy);
  const record = failedToolRecord();
  const planned = planGradleReview(projectRoot, reportBase, options.policy);
  const testsFailures = testsFailuresOrStopped(projectRoot, {
    ...options,
    reportBase,
    kotlinRun,
    failedTools: record,
    reviewPlan: planned?.planFile,
  });
  const plannedReview = planned?.key;
  const finished = {
    reportBase,
    plannedReview,
    kotlinRun,
    failedTools: record.current(),
    testsFailures,
  };
  return withFrozenListings(() => reportsAfterGradleExited(projectRoot, options, finished));
}

function withGradleReports(projectRoot: string, options: JavaRunOptions): JavaReport {
  return withReportBase(options.reportDirectory, (reportBase) =>
    gradleFindings(projectRoot, options, reportBase),
  );
}

type MavenSteps = {
  readonly runMavenPreset: typeof runMavenPreset;
  readonly readModuleReport: typeof readModuleReport;
  readonly startParts: typeof startParts;
};

const MAVEN_STEPS: MavenSteps = { runMavenPreset, readModuleReport, startParts };

function mavenFindings(
  projectRoot: string,
  options: JavaRunOptions,
  steps: MavenSteps,
): JavaReport {
  const run = steps.runMavenPreset(projectRoot, {
    ...options,
    timeoutMs: options.budget?.mavenCommandTimeoutMs,
    pitDeadline: options.budget?.pitDeadlineMs,
    configs: {
      ...toolConfigChoices(projectRoot, options.policy),
      generated: { analyze: options.policy?.analyzeGeneratedSources === true },
    },
    onModules: (modules) => {
      startMavenReuse(projectRoot, modules, options.policy);
    },
  });
  return withFrozenListings(() => reportsAfterMavenExited(projectRoot, options, { run, steps }));
}

function reportsAfterMavenExited(
  projectRoot: string,
  options: JavaRunOptions,
  { run, steps }: { readonly run: ReturnType<typeof runMavenPreset>; readonly steps: MavenSteps },
): JavaReport {
  const { moduleDirs } = run;
  startMavenReview(projectRoot, moduleDirs, options.policy);
  const manifest = mergedRoots(projectRoot, moduleDirs, MAVEN_REPORT_DIRECTORY);
  const { run: aside, joins } = steps.startParts(projectRoot, options, {
    reportRoot: path.join(projectRoot, MAVEN_REPORT_DIRECTORY),
    manifest,
    projects: mavenReportProjects(projectRoot, moduleDirs, MAVEN_REPORT_DIRECTORY),
    unseenModules: run.unseenModules,
  });
  const design = startAfterBuild(
    'maven-design',
    { projectRoot, policy: options.policy, moduleDirs },
    aside,
  );
  const read = steps.readModuleReport(projectRoot, moduleDirs, {
    ...readOptions(options.policy),
    ...joins,
    formatAdvice: run.formatAdvice,
    reportDirectory: MAVEN_REPORT_DIRECTORY,
    completeBuild: run.complete,
    unseenModules: run.unseenModules,
    buildIndex: run.buildIndexReport,
  });
  const index = { projectRoot, report: run.buildIndexReport };
  const reported = moduleDirs.map((moduleDir) => ({
    dir: path.relative(projectRoot, moduleDir),
    reportRoot: path.join(moduleDir, MAVEN_REPORT_DIRECTORY),
  }));
  return {
    findings: [
      ...settledByIndex(read.findings, index),
      ...buildIndexFindings(index),
      ...findingsOf(design()),
      ...failedModuleFindings(run.failedModules, projectRoot),
      ...javaEngineFailures(reported),
    ],
    imports: read.imports,
    testsFailures: run.testsFailures,
    notAffected: run.notAffected,
    runNotes: javaRunNotes(reported, projectRoot),
  };
}

function withRunEngine(options: JavaRunOptions): JavaRunOptions {
  const engineSetting = engineSettingOf(options.environment ?? runnerEnvironment());
  return { ...options, policy: { ...options.policy, engineSetting } };
}

export function buildFindings(
  projectRoot: string,
  given: JavaRunOptions,
  steps: MavenSteps = MAVEN_STEPS,
): JavaReport {
  const options = withRunEngine(given);
  try {
    const { value, runNotes, failures } = withEngineNoticesSync(() =>
      detectJavaBuild(projectRoot, optionalText(options.policy?.['buildTool'])) === 'maven'
        ? mavenFindings(projectRoot, options, steps)
        : withGradleReports(projectRoot, options),
    );
    return {
      ...value,
      findings: [...value.findings, ...failures],
      runNotes: [...value.runNotes, ...runNotes],
    };
  } finally {
    stopReuseAhead();
  }
}
