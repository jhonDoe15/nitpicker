import { describe, expect, it } from 'vitest';
import { parse } from '../test-support/source-runners.mts';
import { affixReplaceRule, findAffixReplaces } from './affix-replace.mts';

function kinds(body: string) {
  const text = `class Names {\n  void use(String name, String root, String path) {\n${body}\n  }\n}\n`;
  return findAffixReplaces(parse(text, { file: 'Names.java', kotlin: false })).map(
    ({ kind }) => kind,
  );
}

function advice(kind: string, kotlin: boolean) {
  return affixReplaceRule.message({ line: 1, symbol: 'replace', key: 'k', kind }, kotlin);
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
    expect(advice('suffix', false)).toContain('not only at the end');
    expect(advice('suffix', false)).toContain('`endsWith` and `substring`');
    expect(advice('prefix', true)).toContain('removes the prefix anywhere');
    expect(advice('prefix', true)).toContain('not only at the start');
    expect(advice('prefix', true)).toContain('`removeSuffix(".git")` or `removePrefix(root)`');
  });
});
