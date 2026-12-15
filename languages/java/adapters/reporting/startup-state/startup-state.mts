import { sourceIndex, type IndexRoots } from '../source-facts/source-index.mts';
import { viewOf, type Finding } from '../source-facts/finding-view.mts';
import { startupFacts, type StartupFacts } from '../source-facts/startup-only.mts';

/**
 * The rules that report a write to shared state on the line of the write, by tool. The PMD and
 * Error Prone constructor rules report what the SpotBugs rule reports in a constructor and are
 * hidden behind it, so they go with it rather than surfacing once it is dropped.
 */
const WRITE_RULES: Readonly<Record<string, readonly string[]>> = {
  spotbugs: ['ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD'],
  pmd: ['AssignmentToNonFinalStatic', 'AtomicGetThenSet'],
  errorprone: ['StaticAssignmentInConstructor'],
};

/** The rules that report a static collection on the line of its declaration, by tool. */
const FIELD_RULES: Readonly<Record<string, readonly string[]>> = {
  pmd: ['MutableStaticCollection'],
};

function isListed(rules: Readonly<Record<string, readonly string[]>>, finding: Finding): boolean {
  return rules[String(finding.tool)]?.includes(String(finding.rule)) === true;
}

function isStateFinding(finding: Finding): boolean {
  return isListed(WRITE_RULES, finding) || isListed(FIELD_RULES, finding);
}

function writtenAtStartup(finding: Finding, facts: StartupFacts): boolean {
  const line = finding.location?.line;
  if (typeof finding.path !== 'string' || typeof line !== 'number') {
    return false;
  }
  return isListed(WRITE_RULES, finding)
    ? facts.atStartup(finding.path, line)
    : isListed(FIELD_RULES, finding) && facts.mutatedOnlyAtStartup(finding.path, line);
}

/**
 * Drops the findings of the shared-state rules on state that only one-shot startup code writes
 * (see `startup-only.mts`): the startup ordering publishes it before any other thread reads it.
 */
export function withoutStartupOnlyState(
  findings: readonly unknown[],
  roots: IndexRoots,
): unknown[] {
  if (!findings.some((finding) => isStateFinding(viewOf(finding)))) {
    return [...findings];
  }
  const facts = startupFacts(sourceIndex(roots));
  return findings.filter((finding) => !writtenAtStartup(viewOf(finding), facts));
}
