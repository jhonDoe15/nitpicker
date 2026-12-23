import { checkstyleRuleName } from '../../../catalog/checkstyle-names.mts';
import { readJavaDocTokens } from '../../doc-comments/java-doc-comments.mts';
import type { JavaFinding } from '../../typed/java-values.mts';

const ONE_STATEMENT = 'OneStatementPerLine';
const STATEMENT_ENDS = /[;{}]$/u;

function straySemicolonLines(source: string): Set<number> {
  const lines = new Set<number>();
  let before = '';
  for (const [index, text] of readJavaDocTokens(source).code.split('\n').entries()) {
    const code = text.trim();
    if (code === ';' && STATEMENT_ENDS.test(before)) {
      lines.add(index + 1);
    }
    before = code || before;
  }
  return lines;
}

export function reviewStraySemicolon(
  read: (file: string) => string,
): (finding: JavaFinding) => JavaFinding[] {
  let file: string | undefined;
  let stray = new Set<number>();
  return (finding) => {
    const line = finding.location?.line;
    if (line === undefined || checkstyleRuleName(finding.rule) !== ONE_STATEMENT) {
      return [finding];
    }
    if (file !== finding.path) {
      file = finding.path;
      stray = straySemicolonLines(read(file));
    }
    return stray.has(line) ? [] : [finding];
  };
}
