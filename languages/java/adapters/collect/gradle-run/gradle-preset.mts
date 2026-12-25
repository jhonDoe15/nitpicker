import path from 'node:path';
import { INIT_SCRIPT } from '../../../catalog/java-build.mts';
import { gradleBudget } from '../../gradle-wrapper/gradle-budget.mts';
import { gradleStages } from '../../gradle-wrapper/gradle-stages.mts';
import type { FailedToolRecord } from '../../gradle-wrapper/partial/failed-tool-tasks.mts';
import { runGradleStage } from '../../red-base/gradle-stage.mts';
import { failingTestsUnlessStopped } from '../../red-base/tests-failed.mts';
import { type JavaRunOptions, budgetOf } from '../../typed/java-run-options.mts';
import type { KotlinRun } from '../../kotlin/kotlin-run.mts';
import { commonArguments, withGradleHosts, withKotlinArguments } from './gradle-arguments.mts';

type PresetRun = JavaRunOptions & {
  readonly reportBase: string;
  readonly kotlinRun?: Pick<KotlinRun, 'withArguments'> | undefined;
  readonly testsFailedModules?: readonly string[];
  readonly testsSkipped: boolean;
  readonly failedTools?: FailedToolRecord;
  readonly reviewPlan?: string | undefined;
};

const CLOCK_SLACK_MS = 2000;

function runJavaPreset(
  projectRoot: string,
  {
    gradle,
    spawn,
    initScript = INIT_SCRIPT,
    policy = {},
    reportBase,
    kotlinRun,
    budget = budgetOf(gradleBudget()),
    testsFailedModules = [],
    testsSkipped,
    environment,
    failedTools,
    reviewPlan,
    warn = { write: () => undefined },
  }: PresetRun,
): void {
  const since = Date.now() - CLOCK_SLACK_MS;
  withKotlinArguments(kotlinRun, (kotlinArguments) => {
    withGradleHosts({ timeoutMs: budget.commandTimeoutMs ?? 0, warn }, (hostArguments) => {
      const common = commonArguments(projectRoot, { environment, reportBase, policy, reviewPlan }, [
        hostArguments,
        kotlinArguments,
      ]);
      const stages = gradleStages(common, {
        projectRoot,
        initScript,
        policy,
        directory: path.join(reportBase, 'tool-config'),
        testsFailedModules,
        testsSkipped,
        budget,
      });
      const checkTests = testsFailedModules.length === 0 && !testsSkipped;
      const run = { gradle, budget, reportBase, policy, spawn, environment, failedTools };
      for (const stage of stages) {
        runGradleStage({ args: stage(), checkTests, projectRoot, since, ...run });
      }
    });
  });
}

export function testsFailuresOrStopped(
  projectRoot: string,
  options: Omit<PresetRun, 'testsFailedModules' | 'testsSkipped'> & {
    readonly failedTools: FailedToolRecord;
  },
): ReturnType<typeof failingTestsUnlessStopped> {
  try {
    return failingTestsUnlessStopped({
      run: runJavaPreset,
      projectRoot,
      options,
      stopped: (error) => options.failedTools.noteStopped(error),
    });
  } catch (error) {
    if (!options.failedTools.noteStopped(error)) {
      throw error;
    }
    return [];
  }
}
