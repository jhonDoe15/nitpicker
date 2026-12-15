import { viewOf, type Finding } from '../source-facts/finding-view.mts';
import path from 'node:path';
import { lazyStartupFacts, type StartupFacts } from './startup-only.mts';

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

const never = (): boolean => false;
const NOTHING_AT_STARTUP: StartupFacts = { atStartup: never, mutatedOnlyAtStartup: never };

function isFactsSource(value: unknown): value is () => StartupFacts {
  return typeof value === 'function';
}

/**
 * The startup facts one report of a project or module reads. A module of a reactor reads the
 * facts the reactor built over the roots of every module, through the module's path prefix.
 * Without them it cannot see a caller in another module, so it drops nothing. A project read
 * whole builds facts over its own roots.
 */
export function moduleStartupFacts(
  projectRoot: string,
  options: Readonly<Record<string, unknown>>,
  sourceRoots: readonly string[],
): () => StartupFacts {
  const shared = options['startupFacts'];
  const reactorRoot = options['reactorRoot'];
  if (isFactsSource(shared)) {
    const prefix = String(options['modulePath']);
    return () => {
      const facts = shared();
      const ask = (kind: keyof StartupFacts) => (file: string, line: number) =>
        facts[kind](`${prefix}/${file}`, line);
      return { atStartup: ask('atStartup'), mutatedOnlyAtStartup: ask('mutatedOnlyAtStartup') };
    };
  }
  if (typeof reactorRoot === 'string' && path.resolve(reactorRoot) !== path.resolve(projectRoot)) {
    return () => NOTHING_AT_STARTUP;
  }
  return lazyStartupFacts({ projectRoot, sourceRoots });
}
