import path from 'node:path';
import { checkstyleRuleName } from '../../catalog/checkstyle-names.mts';
import { readJavaDocTokens } from '../doc-comments/java-doc-comments.mts';
import { skipSpace } from '../doc-comments/doc-scopes.mts';
import type { JavaFinding } from '../typed/java-values.mts';

const LAYOUT = new Set([
  'JavadocContentLocation',
  'JavadocLeadingAsteriskAlign',
  'JavadocMissingLeadingAsterisk',
  'JavadocParagraph',
  'JavadocTagContinuationIndentation',
  'RequireEmptyLineBeforeBlockTagGroup',
  'SingleLineJavadoc',
]);
const NO_DECLARATION =
  /^(?:$|[;{}]|(?:package|import|return|throw|if|while|switch|for|try|assert)\b)/u;

function detachedLines(source: string): Set<number> {
  const { code, docs } = readJavaDocTokens(source);
  const lines = new Set<number>();
  let offset = 0;
  let line = 1;
  for (const [index, doc] of docs.entries()) {
    line += source.slice(offset, doc.start).split('\n').length - 1;
    offset = doc.start;
    const next = skipSpace(code, doc.end);
    const superseded = (docs[index + 1]?.start ?? Infinity) < next;
    if (doc.kind === 'javadoc' && (superseded || NO_DECLARATION.test(code.slice(next)))) {
      for (const [delta] of doc.text.split('\n').entries()) {
        lines.add(line + delta);
      }
    }
  }
  return lines;
}

export function reviewJavadoc(
  read: (file: string) => string,
): (finding: JavaFinding) => JavaFinding[] {
  let file: string | undefined;
  let detached = new Set<number>();
  return (finding) => {
    const line = finding.location?.line;
    if (
      line === undefined ||
      !LAYOUT.has(checkstyleRuleName(finding.rule)) ||
      path.basename(finding.path) === 'package-info.java'
    ) {
      return [finding];
    }
    if (file !== finding.path) {
      file = finding.path;
      detached = detachedLines(read(file));
    }
    return detached.has(line) ? [] : [finding];
  };
}
