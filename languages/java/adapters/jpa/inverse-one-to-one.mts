import path from 'node:path';
import type { JavaFinding } from '../typed/java-values.mts';
import { readSource } from './jpa-source-filters.mts';

const LAZY_RULE = 'JpaLazyFetching';
const INVERSE_ONE_TO_ONE = /^\s*@\s*(?:[\w.]*\.)?OneToOne\s*\([^)]*\bmappedBy\s*=/u;

export const INVERSE_ONE_TO_ONE_ADVICE =
  'Move the foreign key to this side, map the relation from the owning side only, or read these rows through a projection that leaves it out. This is the inverse side of a @OneToOne (mappedBy): its table has no foreign key, so Hibernate runs a select for the relation with every row it loads, and fetch = FetchType.LAZY changes nothing here unless bytecode enhancement is on (with Hibernate 5 also @LazyToOne(LazyToOneOption.NO_PROXY)).';

function startsInverseOneToOne(source: string, line: number): boolean {
  return INVERSE_ONE_TO_ONE.test(
    source
      .split('\n')
      .slice(line - 1)
      .join('\n'),
  );
}

/**
 * Gives JpaLazyFetching findings on the inverse side of a one-to-one their own advice: the rule's fix, writing
 * fetch = LAZY, compiles but changes nothing there without bytecode enhancement, so the relation stays reported
 * with what does help.
 */
export function withInverseOneToOneAdvice(
  findings: readonly JavaFinding[],
  { projectRoot }: { readonly projectRoot: string },
): JavaFinding[] {
  return findings.map((finding) => {
    if (finding.tool !== 'pmd' || finding.rule !== LAZY_RULE) {
      return finding;
    }
    const source = readSource(path.join(projectRoot, finding.path));
    const inverse =
      source !== undefined && startsInverseOneToOne(source, finding.location?.line ?? 1);
    return inverse ? { ...finding, message: INVERSE_ONE_TO_ONE_ADVICE } : finding;
  });
}
