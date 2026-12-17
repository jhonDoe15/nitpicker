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
