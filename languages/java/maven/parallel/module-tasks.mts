import { archunitMatcher } from '../maven-tests.mts';
import { runCoverageTools } from '../quick/maven-test-phase.mts';
import { runGuards } from '../guards/maven-guards.mts';
import { springArchTask } from '../spring/maven-spring-arch.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { callUntyped } from '../../adapters/typed/java-values.mts';
import { textOf } from '../../../../shared/values/readers.mts';

type TaskOptions = Readonly<Record<string, unknown>>;

export function architectureTask(options: TaskOptions): EngineSteps<void> {
  const { module, reportDir, tools, classpaths, pinned, springArch, springRoles } = options;
  return springArchTask({
    module,
    reportDir: textOf(reportDir),
    tools,
    classpaths,
    pinned,
    archRules: springArch,
    springRoles,
    spawn: options['spawn'],
    timeoutMs: options['timeoutMs'],
    environment: options['environment'],
  });
}

export function runModuleChecks(options: TaskOptions): void {
  callUntyped(runGuards, options, options['project']);
  if (options['engineFamilies'] !== true) {
    runSteps(architectureTask({ ...options, module: options['coverageModule'] }));
  }
}

export function runModuleCoverage(options: TaskOptions): void {
  callUntyped(runCoverageTools, {
    ...options,
    isArchunit: callUntyped(archunitMatcher, options['archunitIncludes']),
  });
}
