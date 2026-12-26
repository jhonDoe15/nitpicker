import { archunitMatcher } from '../maven-tests.mts';
import { type CoverageRun, runCoverageTools } from '../quick/maven-test-phase.mts';
import { runGuards } from '../guards/maven-guards.mts';
import { springArchTask } from '../spring/maven-spring-arch.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import type { GuardRun } from '../typed/module-run.mts';

export type ArchitectureOptions = Omit<Parameters<typeof springArchTask>[0], 'module'> & {
  readonly coverageModule: Parameters<typeof springArchTask>[0]['module'];
};

export function architectureTask({
  coverageModule,
  ...options
}: ArchitectureOptions): EngineSteps<void> {
  return springArchTask({ ...options, module: coverageModule });
}

export function runModuleChecks(options: GuardRun & ArchitectureOptions): void {
  runGuards(options);
  if (!options.engineFamilies) {
    runSteps(architectureTask(options));
  }
}

export function runModuleCoverage({
  archunitIncludes,
  ...options
}: Omit<CoverageRun, 'isArchunit'> & { readonly archunitIncludes: string | undefined }): void {
  runCoverageTools({ ...options, isArchunit: archunitMatcher(archunitIncludes) });
}
