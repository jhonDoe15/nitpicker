import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { blankComments } from '../review-rules/java-sources.mts';
import type { JavaFinding } from '../typed/java-values.mts';

const LAZY_RULE = 'JpaLazyFetching';
const INVERSE_ONE_TO_ONE = /^\s*@\s*(?:[\w.]*\.)?OneToOne\s*\([^)]*\bmappedBy\s*=/u;

export const INVERSE_ONE_TO_ONE_ADVICE =
  'Move the foreign key to this side, map the relation from the owning side only, or read these rows through a projection that leaves it out. This is the inverse side of a @OneToOne (mappedBy): its table has no foreign key, so Hibernate runs a select for the relation with every row it loads, and fetch = FetchType.LAZY changes nothing here unless bytecode enhancement is on (with Hibernate 5 also @LazyToOne(LazyToOneOption.NO_PROXY)).';

function startsInverseOneToOneAtColumn(source: string, line: number, column = 1): boolean {
  const rest = source.split('\n').slice(line - 1);
  rest[0] = (rest[0] ?? '').slice(column - 1);
  return INVERSE_ONE_TO_ONE.test(rest.join('\n'));
}

function projectSourceWithStringAwareCommentsBlanked(
  projectRoot: string,
  relative: string,
): string | undefined {
  const root = path.resolve(projectRoot);
  const file = path.resolve(root, relative);
  if (!file.startsWith(root + path.sep)) {
    return undefined;
  }
  return existsSync(file) ? blankComments(readFileSync(file, 'utf8')) : undefined;
}

/**
 * Gives JpaLazyFetching findings on the inverse side of a one-to-one their own advice: the rule's fix, writing
 * fetch = LAZY, compiles but changes nothing there without bytecode enhancement, so the relation stays reported
 * with what does help. The source is read from the finding's column (another annotation may come first on the line),
 * with comments blanked string-aware so a `//` inside a URL literal is kept; a path outside the project is not read.
 */
export function withInverseOneToOneAdvice(
  findings: readonly JavaFinding[],
  { projectRoot }: { readonly projectRoot: string },
): JavaFinding[] {
  return findings.map((finding) => {
    if (finding.tool !== 'pmd' || finding.rule !== LAZY_RULE) {
      return finding;
    }
    const source = projectSourceWithStringAwareCommentsBlanked(projectRoot, finding.path);
    const inverse =
      source !== undefined &&
      startsInverseOneToOneAtColumn(source, finding.location?.line ?? 1, finding.location?.column);
    return inverse ? { ...finding, message: INVERSE_ONE_TO_ONE_ADVICE } : finding;
  });
}
