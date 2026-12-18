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

describe('Javadoc summaries', () => {
  const forbidden = { ...finding(1, 'SummaryJavadoc'), message: 'Forbidden summary fragment.' };

  it.each([
    'orderId',
    'jOOQ',
    'order_id',
    'app.name',
    'app-name',
    '{@code name}',
    '{@link example}',
    '{@summary orderId here.}',
  ])('allows %s as the first word', (word) => {
    const review = reviewJavadoc(() => `/**\n * ${word} of the order.\n */\nclass Example {}`);
    expect(review(forbidden)).toEqual([]);
  });

  it.each(['returns the orderId.', 'gzip level.', 'lowercase.'])(
    'names the lowercase start of %s',
    (text) => {
      const review = reviewJavadoc(() => `/** ${text} */ class Example {}`);
      expect(review(forbidden)[0]?.message).toBe(
        'The Javadoc summary starts with a lowercase letter.',
      );
    },
  );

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
