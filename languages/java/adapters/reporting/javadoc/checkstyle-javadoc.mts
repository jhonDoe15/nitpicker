import path from 'node:path';
import { checkstyleRuleName } from '../../../catalog/checkstyle-names.mts';
import { readJavaDocTokens } from '../../doc-comments/java-doc-comments.mts';
import { skipSpace } from '../../doc-comments/doc-scopes.mts';
import { isLayoutRule } from '../../../messages/rule-messages.mts';
import type { JavaFinding } from '../../typed/java-values.mts';

const JAVADOC_RULE = /Javadoc|BlockTag/u;
const PARAGRAPH = 'JavadocParagraph';
const NO_DECLARATION =
  /^(?:$|[;{}]|(?:package|import|return|throw|if|while|switch|for|try|assert)\b)/u;

type Comment = { readonly detached: boolean; readonly text: string };

function commentsByLine(source: string): Map<number, Comment> {
  const { code, docs } = readJavaDocTokens(source);
  const lines = new Map<number, Comment>();
  let offset = 0;
  let line = 1;
  for (const [index, doc] of docs.entries()) {
    line += source.slice(offset, doc.start).split('\n').length - 1;
    offset = doc.start;
    const next = skipSpace(code, doc.end);
    const superseded = (docs[index + 1]?.start ?? Infinity) < next;
    if (doc.kind !== 'javadoc') {
      continue;
    }
    const comment = {
      detached: superseded || NO_DECLARATION.test(code.slice(next)),
      text: doc.text,
    };
    for (const [delta] of doc.text.split('\n').entries()) {
      lines.set(line + delta, comment);
    }
  }
  return lines;
}

const SUMMARY = 'SummaryJavadoc';
const INLINE_IDENTIFIER = /^\{@(?:code|link)\s/u;
const IDENTIFIER = /^[a-z][\w$]*(?:[A-Z_]|(?<=[\w$]{2})\.[\w$]{2})/u;

function reviewSummary(finding: JavaFinding, text: string): JavaFinding[] {
  const start = text
    .replaceAll(/^[ \t]*\*+/gmu, '')
    .trimStart()
    .replace(/^\{@(?:summary|return)\s+/u, '');
  if (INLINE_IDENTIFIER.test(start) || IDENTIFIER.test(start)) {
    return [];
  }
  return /^[a-z]/u.test(start)
    ? [{ ...finding, message: 'The Javadoc summary starts with a lowercase letter.' }]
    : [finding];
}

function isJavadocLayout(rule: string): boolean {
  return rule === PARAGRAPH || (JAVADOC_RULE.test(rule) && isLayoutRule('checkstyle', rule));
}

function needsComment(rule: string, finding: JavaFinding): boolean {
  if (rule === SUMMARY) {
    return finding.message === 'Forbidden summary fragment.';
  }
  return isJavadocLayout(rule) && path.basename(finding.path) !== 'package-info.java';
}

export function reviewJavadoc(
  read: (file: string) => string,
): (finding: JavaFinding) => JavaFinding[] {
  let file: string | undefined;
  let comments = new Map<number, Comment>();
  return (finding) => {
    const line = finding.location?.line;
    const rule = checkstyleRuleName(finding.rule);
    if (line === undefined || !needsComment(rule, finding)) {
      return [finding];
    }
    if (file !== finding.path) {
      file = finding.path;
      comments = commentsByLine(read(file));
    }
    const comment = comments.get(line);
    if (comment === undefined) {
      return [finding];
    }
    if (rule === SUMMARY) {
      return reviewSummary(finding, comment.text);
    }
    return comment.detached ? [] : [finding];
  };
}
