import { describe, expect, it } from 'vitest';
import { ingestCheckstyle } from './checkstyle.mts';

const PARSE_ERROR =
  'Javadoc comment at column 4 has parse error. ' +
  'Details: no viable alternative at input &apos;{@link getDefaultItem()&apos;';
const CHECKS = 'com.puppycrawl.tools.checkstyle.checks';

function report(errors: readonly string[]): string {
  return `<checkstyle><file name="/work/app/src/main/java/p/Item.java">${errors.join('')}</file></checkstyle>`;
}

function row(line: number, message: string, check: string): string {
  return `<error line="${String(line)}" severity="error" message="${message}" source="${CHECKS}.javadoc.${check}"/>`;
}

function parseError(source: string, line = 3): string {
  return `<error line="${String(line)}" severity="error" message="${PARSE_ERROR}" source="${CHECKS}.${source}"/>`;
}

describe('Javadoc parse errors', () => {
  it('reports one unparsable comment once instead of once per Javadoc check', () => {
    const xml = report([
      parseError('javadoc.SummaryJavadocCheck'),
      parseError('imports.UnusedImportsCheck'),
      parseError('javadoc.JavadocParagraphCheck'),
      parseError('javadoc.AtclauseOrderCheck'),
    ]);
    const { findings } = ingestCheckstyle(xml, { root: '/work/app' });
    expect(findings.map((finding) => [finding.rule, finding.location?.line])).toEqual([
      ['JavadocParse', 3],
    ]);
    expect(findings[0]?.message).toBe(PARSE_ERROR.replaceAll('&apos;', "'"));
  });

  it('keeps one parse error for each unparsable comment of a file', () => {
    const xml = report([
      parseError('javadoc.SummaryJavadocCheck', 3),
      parseError('javadoc.JavadocParagraphCheck', 3),
      parseError('javadoc.SummaryJavadocCheck', 9),
    ]);
    expect(ingestCheckstyle(xml, { root: '/work/app' }).findings).toHaveLength(2);
  });

  it('reports a comment once when the engine and Checkstyle both name it', () => {
    const file = (name: string, error: string): string =>
      `<file name="/work/app/${name}">${error}</file>`;
    const engine = parseError('javadoc.SummaryJavadocCheck');
    const own = parseError('javadoc.JavadocTagContinuationIndentationCheck');
    const xml = `<checkstyle>${file('A.java', own)}${file('A.java', engine)}${file('B.java', engine)}</checkstyle>`;
    const { findings } = ingestCheckstyle(xml, { root: '/work/app' });
    expect(findings.map((finding) => finding.path)).toEqual(['A.java', 'B.java']);
  });

  it('counts the parse errors that name no line as one comment', () => {
    const noLine = `<error severity="error" message="${PARSE_ERROR}" source="${CHECKS}.javadoc.SummaryJavadocCheck"/>`;
    const noMessage = `<error line="1" severity="error" source="${CHECKS}.javadoc.SummaryJavadocCheck"/>`;
    const xml = report([noLine, noLine, noMessage]);

    expect(ingestCheckstyle(xml, { root: '/work/app' }).findings).toHaveLength(2);
  });

  it('still reports the findings of a comment that parses', () => {
    const xml = report([
      parseError('javadoc.SummaryJavadocCheck'),
      row(12, 'First sentence of Javadoc is missing an ending period.', 'SummaryJavadocCheck'),
      row(12, 'Wrong order of tags.', 'AtclauseOrderCheck'),
    ]);
    expect(
      ingestCheckstyle(xml, { root: '/work/app' }).findings.map((finding) => finding.rule),
    ).toEqual([
      'JavadocParse',
      `${CHECKS}.javadoc.SummaryJavadocCheck`,
      `${CHECKS}.javadoc.AtclauseOrderCheck`,
    ]);
  });
});
