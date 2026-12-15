import { viewOf, type Finding } from '../source-facts/finding-view.mts';
import type { StartupFacts } from './startup-only.mts';

/**
 * The rules that report a write to shared state on the line of the write, by tool. Constructors
 * are never startup code, so the constructor rules hidden behind the SpotBugs one are not here.
 */
const WRITE_RULES: Readonly<Record<string, readonly string[]>> = {
  spotbugs: ['ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD'],
  pmd: ['AtomicGetThenSet'],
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
 * The facts are read from the sources of every module once per run, and only when some finding
 * needs them, so a caller in another module counts.
 */
export function withoutStartupOnlyState(
  findings: readonly unknown[],
  startup: () => StartupFacts,
): unknown[] {
  if (!findings.some((finding) => isStateFinding(viewOf(finding)))) {
    return [...findings];
  }
  const facts = startup();
  return findings.filter((finding) => !writtenAtStartup(viewOf(finding), facts));
}
