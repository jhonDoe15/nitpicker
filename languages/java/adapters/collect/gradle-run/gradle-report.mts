import type { KotlinRun } from '../../kotlin/kotlin-run.mts';
import path from 'node:path';
import { readOptions } from '../../options/java-read-options.mts';
import { readJavaFindings } from '../../reporting/java-reports.mts';
import { readNotAffected } from '../../gradle-reports/report-modules.mts';
import { reportModuleProjects } from '../../../builds/project-wide.mts';
import { startAfterBuild } from '../../../builds/reuse-ahead/after-build/after-build.mts';
import { startGradleReuse } from '../../../builds/reuse-ahead/reuse-start.mts';
import {
  type failingTestsUnlessStopped,
  withRootSourceRoots,
} from '../../red-base/tests-failed.mts';
import { gradleDesignModules } from '../../design/design-modules.mts';
import { findingsOf } from '../../typed/java-values.mts';
import { startSpringFindings } from '../../reporting/spring-config/spring-config-findings.mts';
import { startParts } from '../after-build/started-parts.mts';
import type { JavaReport, JavaRunOptions } from '../../typed/java-run-options.mts';
import {
  type FailedToolTasks,
  keptModuleFindings,
  skippedModuleFindings,
} from '../../gradle-wrapper/partial/failed-tool-tasks.mts';
import { checkedModules, isWholeBuild, missesModules } from '../checked-modules.mts';
import { runnerEnvironment } from '../../../maven/parallel/calls/call-environment.config.mts';
import { startGradleIndex } from '../../../builds/build-index/gradle-index.mts';
import { INDEX_REPORT } from '../../../builds/build-index/index-run.mts';
import { settledByIndex } from '../../../builds/build-index/settle.mts';
import { buildIndexFindings } from '../../../builds/build-index/rows/index-rows.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { once } from '../../../../../shared/values/caching/memoized.mts';
import { startGradleEffects } from '../../../builds/effects/gradle-effects.mts';
import { javaEngineFailures, javaRunNotes } from '../../../builds/paths/outside-roots.mts';
import { leanRerunNotes } from '../../gradle-wrapper/memory/lean-rerun.mts';

export type FinishedGradle = {
  readonly reportBase: string;
  readonly plannedReview: string | undefined;
  readonly kotlinRun: KotlinRun | undefined;
  readonly failedTools: FailedToolTasks;
  readonly testsFailures: ReturnType<typeof failingTestsUnlessStopped>;
};

type GradleReport = FinishedGradle & {
  readonly report: ReturnType<typeof checkedModules>;
  readonly awaitEngineReports: () => void;
};

function startEngineReports(
  { reportBase, report }: Pick<GradleReport, 'reportBase' | 'report'>,
  environment: JavaRunOptions['environment'],
): () => void {
  const reportRoots = report.modules.map((module) => module.reportRoot);
  const joinEffects = startGradleEffects(reportRoots, { environment: environment ?? {} });
  const joinIndex = startGradleIndex(reportBase, environment ?? runnerEnvironment());
  return once(() => {
    joinEffects();
    joinIndex();
  });
}

function startReportParts(
  projectRoot: string,
  options: JavaRunOptions,
  { reportBase, report, unseenModules }: GradleReport & { readonly unseenModules: boolean },
) {
  const { modules, manifest } = report;
  const { run, joins } = startParts(projectRoot, options, {
    reportRoot: reportBase,
    manifest,
    projects: reportModuleProjects(modules, 'root'),
    unseenModules,
  });
  const read = readOptions(options.policy);
  const spring = { manifest, options: read, modules };
  const errorProne = { projectRoot, modules, javaStyle: textOf(read['javaStyle']) };
  const design = {
    projectRoot,
    policy: options.policy,
    modules: gradleDesignModules(report),
    reportBase,
  };
  return {
    joins: {
      ...joins,
      springFindings: startSpringFindings(projectRoot, spring, run),
      errorProne: startAfterBuild('error-prone', errorProne, run),
    },
    design: startAfterBuild('gradle-design', design, run),
  };
}

function readGradleReport(
  projectRoot: string,
  options: JavaRunOptions,
  finished: GradleReport,
): JavaReport {
  const { reportBase, report, plannedReview, kotlinRun, failedTools, testsFailures } = finished;
  startGradleReuse(projectRoot, report, { policy: options.policy, planned: plannedReview });
  const unseenModules = missesModules(report, failedTools, projectRoot);
  const { joins, design } = startReportParts(projectRoot, options, {
    ...finished,
    unseenModules,
  });
  const buildIndex = path.join(reportBase, INDEX_REPORT);
  const read = readJavaFindings(projectRoot, {
    ...readOptions(options.policy),
    ...joins,
    formatAdvice: kotlinRun?.advice,
    reportBase,
    report,
    completeBuild: isWholeBuild(report, failedTools, projectRoot),
    unseenModules,
    awaitEngineReports: finished.awaitEngineReports,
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
    runNotes: [...javaRunNotes(report.modules, projectRoot), ...leanRerunNotes(reportBase)],
  };
}

export function reportsAfterGradleExited(
  projectRoot: string,
  options: JavaRunOptions,
  finished: FinishedGradle,
): JavaReport {
  const { reportBase, failedTools } = finished;
  const preset = options.policy?.preset ?? 'java';
  const report = checkedModules(failedTools, { reportBase, preset, projectRoot });
  const awaitEngineReports = startEngineReports({ reportBase, report }, options.environment);
  try {
    return readGradleReport(projectRoot, options, { ...finished, report, awaitEngineReports });
  } finally {
    awaitEngineReports();
  }
}
