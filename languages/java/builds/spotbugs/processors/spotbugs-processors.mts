import { existsSync, statSync } from 'node:fs';
import { processorKind, type ProcessorKind } from '../spotbugs-lombok.mts';
import { lombokVersionOf } from '../spotbugs-lombok-version.mts';
import { processorWholeReason, type ProcessorFacts } from './processor-whole.mts';

/** What the build tells the engine's SpotBugs rule about the module's annotation processors. */
export type ProcessorPlan = {
  readonly sources: readonly string[];
  readonly classes?: readonly string[];
  readonly processorPath: readonly string[];
  readonly processors?: ProcessorKind;
  readonly lombokVersion?: string;
  readonly runsProcessors: boolean;
  /** The compiler arguments the project passes, which can turn processing off. */
  readonly projectArguments?: readonly string[];
  /** The folders the build's compile let processors write sources to. */
  readonly processorOutputs?: readonly string[];
};

export function lombokVersionIn(plan: ProcessorPlan): string | undefined {
  return plan.lombokVersion ?? lombokVersionOf(plan.processorPath);
}

function factsOf(plan: ProcessorPlan): ProcessorFacts {
  const version = lombokVersionIn(plan);
  return {
    runs: plan.runsProcessors,
    kind: () => plan.processors ?? processorKind(plan.processorPath),
    lombokVersions: version === undefined ? [] : [version],
    sources: plan.sources,
    projectArguments: plan.projectArguments ?? [],
    ownClasses: plan.classes ?? [],
    processorOutputs: (plan.processorOutputs ?? []).filter(
      (root) => existsSync(root) && statSync(root).isDirectory(),
    ),
  };
}

/**
 * Why SpotBugs keeps running every pattern on the module, if it does. The reasons are Error Prone's; a processor
 * that is not Lombok is checked by the engine's class audit, and Lombok with no known version cannot be called tested.
 */
export function spotbugsWholeReason(plan: ProcessorPlan): string | undefined {
  const facts = factsOf(plan);
  const shared = processorWholeReason(facts);
  if (shared !== undefined) {
    return shared;
  }
  const unversioned = facts.lombokVersions.length === 0 && facts.kind() === 'lombok';
  return unversioned ? 'it runs annotation processors that may rewrite classes' : undefined;
}
