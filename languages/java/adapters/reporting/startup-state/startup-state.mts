import { viewOf, type Finding } from '../source-facts/finding-view.mts';
import path from 'node:path';
import { never } from '../../../../../shared/values/no-ops/no-ops.mts';
import { lazyStartupFacts, type StartupFacts } from './startup-only.mts';

const WRITE_RULES: Readonly<Record<string, readonly string[]>> = {
  spotbugs: ['ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD'],
  pmd: ['AtomicGetThenSet'],
};

const FIELD_RULES: Readonly<Record<string, readonly string[]>> = {
  pmd: ['MutableStaticCollection'],
};

function isListed(rules: Readonly<Record<string, readonly string[]>>, finding: Finding): boolean {
  return rules[String(finding.tool)]?.includes(String(finding.rule)) === true;
}

function isStateFinding(finding: Finding): boolean {
  return isListed(WRITE_RULES, finding) || isListed(FIELD_RULES, finding);
}

function columnOf(finding: Finding): number | undefined {
  const column = finding.location?.column;
  return typeof column === 'number' && column > 0 ? column : undefined;
}

function writtenAtStartup(finding: Finding, facts: StartupFacts): boolean {
  const line = finding.location?.line;
  if (typeof finding.path !== 'string' || typeof line !== 'number') {
    return false;
  }
  return isListed(WRITE_RULES, finding)
    ? facts.atStartup(finding.path, line)
    : isListed(FIELD_RULES, finding) &&
        facts.mutatedOnlyAtStartup(finding.path, line, columnOf(finding));
}

/**
 * Drops the findings of the shared-state rules on state that only one-shot startup code writes, and
 * on writes that give a field the value the settings hold (see `startup-only.mts`). The facts are
 * read from the sources of every module once per run, and only when some finding needs them, so a
 * caller in another module counts. The one constructor that counts as startup code is a private
 * one that only the static initialiser of its class runs.
 */
export function withoutStartupOnlyState<Found>(
  findings: readonly Found[],
  startup: () => StartupFacts,
): Found[] {
  if (!findings.some((finding) => isStateFinding(viewOf(finding)))) {
    return [...findings];
  }
  const facts = startup();
  return findings.filter((finding) => !writtenAtStartup(viewOf(finding), facts));
}

const NOTHING_AT_STARTUP: StartupFacts = { atStartup: never, mutatedOnlyAtStartup: never };

function isFactsSource(value: unknown): value is () => StartupFacts {
  return typeof value === 'function';
}

/**
 * The startup facts one report of a project or module reads. They may drop findings only when the
 * run is known to hold the whole build, every module present and none failed or left out, since
 * a caller in a missing module would go unseen. A module of such a reactor reads the facts the
 * reactor built over every module's roots, through its path prefix; a whole build of one project
 * builds facts over its own roots. Any other run drops nothing.
 */
export function moduleStartupFacts(
  projectRoot: string,
  options: Readonly<Record<string, unknown>>,
  sourceRoots: readonly string[],
): () => StartupFacts {
  const shared = options['startupFacts'];
  if (isFactsSource(shared)) {
    const prefix = String(options['modulePath']);
    return () => {
      const facts = shared();
      return {
        atStartup: (file, line) => facts.atStartup(path.posix.join(prefix, file), line),
        mutatedOnlyAtStartup: (file, line, column) =>
          facts.mutatedOnlyAtStartup(path.posix.join(prefix, file), line, column),
      };
    };
  }
  if (options['completeBuild'] !== true) {
    return () => NOTHING_AT_STARTUP;
  }
  return lazyStartupFacts({ projectRoot, sourceRoots });
}
