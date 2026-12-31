import path from 'node:path';
import { readOptions } from '../options/java-read-options.mts';
import { toolConfigChoices } from '../tool-config/tool-config-choices.mts';
import { runMavenPreset } from '../../maven/maven-build.mts';
import { removeAnsweredReports, runAnsweredPreset } from '../../maven/answered/answered-preset.mts';
import {
  coveredAnswer,
  leftToGradle,
  usesOwnRunner,
} from '../../builds/gradle-answer/own-runner.mts';
import { failedModuleFindings } from '../../maven/reactor/failed-modules.mts';
import { MAVEN_REPORT_DIRECTORY } from '../../maven/typed/maven-values.mts';
import { answeredReportReader } from '../../maven/answered/answered-report.mts';
import { detectJavaBuild } from '../../catalog/java-build.mts';
import { mavenReportProjects, mergedRoots } from '../../builds/java-modules.mts';
import { startAfterBuild } from '../../builds/reuse-ahead/after-build/after-build.mts';
import { readModuleReport } from './module-report.mts';
import { resolveKotlinRun } from '../kotlin/kotlin-run.mts';
import { findingsOf } from '../typed/java-values.mts';
import { startParts } from './after-build/started-parts.mts';
import type { JavaReport, JavaRunOptions } from '../typed/java-run-options.mts';
import { optionalText } from '../../../../shared/values/readers.mts';
import { stopReuseAhead } from '../../builds/reuse-ahead/reuse-ahead.mts';
import {
  planGradleReview,
  startMavenReuse,
  startMavenReview,
} from '../../builds/reuse-ahead/reuse-start.mts';
import { failedToolRecord } from '../gradle-wrapper/partial/failed-tool-tasks.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import { settledByIndex } from '../../builds/build-index/settle.mts';
import { buildIndexFindings } from '../../builds/build-index/rows/index-rows.mts';
import { withReportBase } from './report-base/report-base.mts';
import { javaEngineFailures, javaRunNotes } from '../../builds/paths/outside-roots.mts';
import { engineSettingOf } from '../../../../shared/engine/setting/engine-setting.mts';
import { withEngineNoticesSync } from '../../../../shared/engine/notices/notice-scope.mts';
import { withFrozenProjectListing } from '../../../../shared/project-files/project-files.mts';
import { withFrozenReads } from '../../../../shared/values/caching/frozen-reads.mts';
import { testsFailuresOrStopped } from './gradle-run/gradle-preset.mts';
import { reportsAfterGradleExited } from './gradle-run/gradle-report.mts';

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
  return withFrozenReads(() =>
    withFrozenProjectListing(projectRoot, () =>
      reportsAfterGradleExited(projectRoot, options, finished),
    ),
  );
}

function withGradleReports(projectRoot: string, options: JavaRunOptions): JavaReport {
  return withReportBase(options.reportDirectory, (reportBase) =>
    gradleFindings(projectRoot, options, reportBase),
  );
}

function gradleProjectFindings(
  projectRoot: string,
  options: JavaRunOptions,
  steps: MavenSteps,
): JavaReport {
  if (!usesOwnRunner(options)) {
    return withGradleReports(projectRoot, options);
  }
  const covered = coveredAnswer(projectRoot, options);
  if ('left' in covered) {
    const report = withGradleReports(projectRoot, options);
    return { ...report, runNotes: [...report.runNotes, leftToGradle(covered.left)] };
  }
  const { answer, timedOut = [] } = covered;
  try {
    return mavenFindings(projectRoot, options, {
      ...steps,
      readModuleReport: answeredReportReader(answer.modules),
      runMavenPreset: (root, preset) => runAnsweredPreset(root, { ...preset, answer, timedOut }),
    });
  } finally {
    removeAnsweredReports(projectRoot, answer.modules);
  }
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
  try {
    return withFrozenReads(() =>
      withFrozenProjectListing(projectRoot, () =>
        reportsAfterMavenExited(projectRoot, options, { run, steps }),
      ),
    );
  } finally {
    run.awaitBuildIndex();
  }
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
    awaitEngineReports: run.awaitBuildIndex,
    buildIndex: run.buildIndexReport,
  });
  run.awaitBuildIndex();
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
        : gradleProjectFindings(projectRoot, options, steps),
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
