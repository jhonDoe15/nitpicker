import { describe, expect, it } from 'vitest';
import { AFFIX_REPLACE_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { wholeFileRunners } from '../test-support/source-runners.mts';
import { affixReplaceRule } from './affix-replace.mts';

const run = wholeFileRunners(AFFIX_REPLACE_RULE, 'Names');

function kinds(body: string) {
  const text = `class Names {\n  void use(String name, String root, String path) {\n${body}\n  }\n}\n`;
  return run.java(text);
}

function advice(kind: string, kotlin: boolean) {
  return affixReplaceRule.message({ kind }, kotlin);
}

describe('a replace that is not an affix removal', () => {
  it('leaves a character replacement alone', () => {
    expect(kinds('String x = name.replace(\'/\', "");')).toEqual([]);
  });

  it('reports a removal that follows an unrelated statement', () => {
    expect(kinds('int a = 1; String rel = path.replace(root, "");')).toEqual(['prefix']);
  });
});

describe('the advice for a removal', () => {
  it('names the anchored form of the language and the end it removes from', () => {
    expect(advice('suffix', false)).toBe(
      '`replace` removes the suffix anywhere in the text, not only at the end (`blog.git.io` ' +
        'loses its `.git`). Remove it with an anchored check: `endsWith` and `substring`, or ' +
        '`startsWith` and `substring` for a prefix.',
    );
    expect(advice('prefix', true)).toBe(
      '`replace` removes the prefix anywhere in the text, not only at the start ' +
        '(`blog.git.io` loses its `.git`). Remove it with an anchored check: ' +
        '`removeSuffix(".git")` or `removePrefix(root)`.',
    );
  });
});
