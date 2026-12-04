import { lombokMarksGenerated, type ProcessorKind } from '../spotbugs-lombok.mts';
import { marksGeneratedByDefault } from '../spotbugs-lombok-version.mts';

const TESTED_LOMBOK = { lowest: '1.18.38', highest: '1.18.48' } as const;
const PROC_OPTIONS = new Set(['-proc:none', '-proc:only']);

function versionParts(version: string): number[] {
  return version.split(/[.-]/u).map((part) => Number.parseInt(part, 10) || 0);
}

function compareVersions(left: string, right: string): number {
  const [a, b] = [versionParts(left), versionParts(right)];
  const width = Math.max(a.length, b.length);
  const at = Array.from({ length: width }, (_, index) => index).find(
    (index) => (a[index] ?? -1) !== (b[index] ?? -1),
  );
  return at === undefined ? 0 : (a[at] ?? -1) - (b[at] ?? -1);
}

export function lombokTested(version: string): boolean {
  return (
    compareVersions(version, TESTED_LOMBOK.lowest) >= 0 &&
    compareVersions(version, TESTED_LOMBOK.highest) <= 0
  );
}

/** What a tool's adapter found about the annotation processors of one source set. `kind` is read only when Lombok runs. */
export type ProcessorFacts = {
  readonly runs: boolean;
  readonly kind: () => ProcessorKind;
  readonly lombokVersions: readonly string[];
  readonly sources: readonly string[];
  readonly projectArguments: readonly string[];
  readonly ownClasses: readonly string[];
  readonly processorOutputs: readonly string[];
};

function lombokReason({ kind, sources, lombokVersions }: ProcessorFacts): string | undefined {
  if (kind() !== 'lombok') {
    return 'it runs Lombok next to an annotation processor that may rewrite classes';
  }
  return lombokMarksGenerated(sources, marksGeneratedByDefault(lombokVersions[0]))
    ? undefined
    : 'it runs Lombok under a lombok.config that does not mark what Lombok writes';
}

function processorReason(facts: ProcessorFacts): string | undefined {
  if (!facts.runs) {
    return undefined;
  }
  const off = facts.projectArguments.find((argument) => PROC_OPTIONS.has(argument));
  if (off !== undefined) {
    return `it runs annotation processors and the project compiles with ${off}`;
  }
  if (facts.ownClasses.length === 0) {
    return 'it runs annotation processors and the build names no class folders to compare its classes with';
  }
  return facts.processorOutputs.length === 0
    ? 'it runs annotation processors and the folder they write sources to is missing'
    : undefined;
}

/**
 * Why a source set must stay whole on the JVM tool because of Lombok or annotation processors, if it must. Error Prone
 * and SpotBugs share it, so the engine answers for the same source sets in both.
 */
export function processorWholeReason(facts: ProcessorFacts): string | undefined {
  const untested = facts.lombokVersions.find((version) => !lombokTested(version));
  if (untested !== undefined) {
    const { lowest, highest } = TESTED_LOMBOK;
    return `it runs Lombok ${untested}, outside the versions compared with Error Prone (${lowest} to ${highest})`;
  }
  return (
    (facts.lombokVersions.length > 0 ? lombokReason(facts) : undefined) ?? processorReason(facts)
  );
}
