import { describe, expect, it } from 'vitest';
import { reviewJavadoc } from './checkstyle-javadoc.mts';

const PARAGRAPH = 'com.puppycrawl.tools.checkstyle.checks.javadoc.JavadocParagraphCheck';
const HEADER = '/** License.\n *\n * More.\n */\n';

function finding(line: number, rule = PARAGRAPH, path = 'Example.java') {
  return { tool: 'checkstyle', path, rule, location: { line } };
}

describe('Javadoc layout', () => {
  it('drops layout findings inside a license but keeps defects and attached docs', () => {
    const source = HEADER + 'package demo;\n' + HEADER + '// note\nclass Example {}';
    const review = reviewJavadoc(() => source);
    const parse = finding(3, 'JavadocParse');
    const attached = finding(8);
    expect([finding(3), parse, attached].flatMap(review)).toEqual([parse, attached]);
  });

  it.each([
    'JavadocContentLocation',
    'JavadocLeadingAsteriskAlign',
    'JavadocMissingLeadingAsterisk',
    'JavadocTagContinuationIndentation',
    'RequireEmptyLineBeforeBlockTagGroup',
    'SingleLineJavadoc',
  ])('drops %s inside a license', (rule) => {
    expect(reviewJavadoc(() => HEADER + 'package demo;')(finding(3, rule))).toEqual([]);
  });

  it.each(['JavadocMethod', 'CommentsIndentation'])('keeps %s inside a license', (rule) => {
    const kept = finding(3, rule);
    expect(reviewJavadoc(() => HEADER + 'package demo;')(kept)).toEqual([kept]);
  });

  it('keeps package documentation and skips a comment at the end of a file', () => {
    const review = reviewJavadoc(() => HEADER + 'package demo;\n' + HEADER);
    const info = finding(3, PARAGRAPH, 'demo/package-info.java');
    expect([info, finding(8)].flatMap(review)).toEqual([info]);
  });

  it('checks only the last of two consecutive doc comments', () => {
    const review = reviewJavadoc(() => HEADER + HEADER + 'class Example {}');
    expect([finding(3), finding(7)].flatMap(review)).toEqual([finding(7)]);
  });
});

describe('Javadoc layout around other comments', () => {
  it('keeps a finding on a line that no doc comment covers and one without a line', () => {
    const source = '/// Markdown.\nclass Example {}\n' + HEADER + 'class Other {}';
    const review = reviewJavadoc(() => source);
    const outside = finding(2);
    const unplaced = { tool: 'checkstyle', path: 'Example.java', rule: PARAGRAPH };

    expect([outside, unplaced, finding(5)].flatMap(review)).toEqual([
      outside,
      unplaced,
      finding(5),
    ]);
  });

  it('reads each file once and switches comments with the file', () => {
    const reads: string[] = [];
    const review = reviewJavadoc((file) => {
      reads.push(file);
      return file === 'A.java' ? HEADER + 'package demo;' : HEADER + 'class B {}';
    });

    expect(
      [finding(3, PARAGRAPH, 'A.java'), finding(3, PARAGRAPH, 'B.java')].flatMap(review),
    ).toEqual([finding(3, PARAGRAPH, 'B.java')]);
    expect(reads).toEqual(['A.java', 'B.java']);
  });
});

describe('Javadoc summaries', () => {
  const forbidden = { ...finding(1, 'SummaryJavadoc'), message: 'Forbidden summary fragment.' };

  it.each([
    'orderId',
    'jOOQ',
    'order_id',
    'app.name',
    'app.log4j-level',
    '{@code name}',
    '{@link example}',
    '{@summary orderId here.}',
  ])('allows %s as the first word', (word) => {
    const review = reviewJavadoc(() => `/**\n * ${word} of the order.\n */\nclass Example {}`);
    expect(review(forbidden)).toEqual([]);
  });

  it.each([
    'returns the orderId.',
    'gzip level.',
    'lowercase.',
    'e.g. foo bar.',
    'i.e. this.',
    'etc.',
    'non-null value.',
    'read-only view.',
  ])('names the lowercase start of %s', (text) => {
    const review = reviewJavadoc(() => `/** ${text} */ class Example {}`);
    expect(review(forbidden)[0]?.message).toBe(
      'The Javadoc summary starts with a lowercase letter.',
    );
  });

  it('keeps other forbidden fragments and missing periods', () => {
    const review = reviewJavadoc(() => '/** This method returns a value. */\n/** orderId */');
    const period = {
      ...forbidden,
      location: { line: 2 },
      message: 'First sentence of Javadoc is missing an ending period.',
    };
    expect([forbidden, period].flatMap(review)).toEqual([forbidden, period]);
  });
});
