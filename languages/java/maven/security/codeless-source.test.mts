import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { declaresNothing } from './codeless-source.mts';

const projectWith = useTempProjects('nitpicker-codeless-source-');

function nothingIn(text: string): boolean {
  return declaresNothing(path.join(projectWith({ 'Old.java': text }), 'Old.java'));
}

describe('declaresNothing', () => {
  it.each([
    '',
    '\uFEFF\n',
    '// class A {}',
    '/* class A {} */\r\n',
    'package p;\nimport java.util.*;\nimport static p.B.c;;\n/* class A { String s = "*"; } */\n',
  ])('is true for %j', (text) => {
    expect(nothingIn(text)).toBe(true);
  });

  it.each([
    'class A {}',
    'package p; interface A {}',
    'package p; @Deprecated enum A { B }',
    '// note\rclass A {}',
    String.raw`// a \u000a class A {}`,
    '/* class A {}',
    'package p',
    'void main() {}',
  ])('is false for %j', (text) => {
    expect(nothingIn(text)).toBe(false);
  });
});
