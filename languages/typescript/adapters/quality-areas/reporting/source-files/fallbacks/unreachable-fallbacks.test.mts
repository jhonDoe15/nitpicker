import { describe, expect, it } from 'vitest';
import { requiredGroups } from './required-groups.mts';
import { withoutUnreachableFallbacks } from './unreachable-fallbacks.mts';

const FILE = '/project/src/parts.ts';

function spanAt(source: string, offset: number) {
  const before = source.slice(0, offset).split('\n');
  return { start: { line: before.length, column: before.at(-1)?.length ?? 0 } };
}

function armsLeft(source: string, count = 0) {
  const starts = [source.indexOf('=> ') + 3, source.lastIndexOf('??') + 3];
  const branch = { type: 'binary-expr', locations: starts.map((start) => spanAt(source, start)) };
  const coverage = { b: { '0': [1, count] }, branchMap: { '0': branch } };
  const counted = withoutUnreachableFallbacks(coverage, source, FILE);
  expect(counted.branchMap?.['0']?.locations).toHaveLength(counted.b?.['0']?.length ?? -1);
  return counted.b?.['0'];
}

const MATCH = 'const match = /(a)(b)?(?<name>c)/.exec(text); if (match === null) { return; }';

describe('the arm of a ?? whose left side is always present', () => {
  it.each([
    `${MATCH} use(match[1] ?? '');`,
    `${MATCH} use(match[0] ?? '');`,
    `${MATCH} use((match[1]) ?? '');`,
    `${MATCH} use(match.groups?.name ?? '');`,
    `${MATCH} use(match.groups?.['name'] ?? '');`,
    `${MATCH} const groups = match.groups; use(groups.name ?? '');`,
    `const PAIR = /(a)/u; const match = text.match(PAIR); if (!match) { return; } use(match[1] ?? '');`,
    `for (const match of text.matchAll(/(a)/g)) { use(match[1] ?? ''); }`,
    `use(text.split('/')[0] ?? '');`,
    `${MATCH} const [, first] = match; use(match[1] ?? '');`,
    `const match = /(a)/.exec(text); use(match ? (match[1] ?? '') : 'none');`,
    `const match = /(a)/.exec(text); if (match) { use(match[1] ?? ''); }`,
    `const match = /(a)/.exec(text); use(match && (match[1] ?? ''));`,
    `use(text.split(/\\n/u)[0] ?? '');`,
    `const lines = text.split('\\n'); log(lines.length, ...lines); use(lines[0] ?? '');`,
  ])('is not counted: %s', (body) => {
    expect(armsLeft(`export const run = (text) => { ${body} };`)).toEqual([1]);
  });

  it.each([
    `${MATCH} use(match[2] ?? '');`,
    `${MATCH} use(match[9] ?? '');`,
    `${MATCH} use(match[index] ?? '');`,
    `use(other ?? '');`,
    `${MATCH} match[1]++; use(match[1] ?? '');`,
    `${MATCH} --match[1]; use(match[1] ?? '');`,
    `for (const match of rows) { use(match[1] ?? ''); }`,
    `for (const match of text.matchAll(PATTERN)) { use(match[1] ?? ''); }`,
    `const match = text.match(); use(match[1] ?? '');`,
    `const match = /(a)/.exec(text); const chosen = other || match; clear(chosen); use(match[1] ?? '');`,
    `${MATCH} use(match.index ?? '');`,
    `${MATCH} use(match.groups?.other ?? '');`,
    `const match = /(a)/.exec(text); use(match?.[1] ?? '');`,
    `const match = /(?<name>a)/.exec(text); use(match?.groups?.name ?? '');`,
    `use(/(a)/.exec(text)?.[1] ?? '');`,
    `let match = /(a)/.exec(text); match = other; use(match[1] ?? '');`,
    `const match = /(a)/v.exec(text); use(match[1] ?? '');`,
    `const match = text.match(/(a)/g); use(match[1] ?? '');`,
    `const match = text.match(PATTERN); use(match[1] ?? '');`,
    `const match = find(text); use(match[1] ?? '');`,
    `const match = /(a)/.exec(text); match[1] = undefined; use(match[1] ?? '');`,
    `const match = /(a)/.exec(text); { const match = []; use(match[1] ?? ''); }`,
    `for (const match of text.split(/(a)/)) { use(match[1] ?? ''); }`,
    `${MATCH} match.groups.name = undefined; use(match.groups.name ?? '');`,
    `${MATCH} delete match.groups.name; use(match.groups.name ?? '');`,
    `const first = second; const second = first; use(first[0] ?? '');`,
    `use(text.split('/')[1] ?? '');`,
    `use(text.split('')[0] ?? '');`,
    `use(text.split(/x*/)[0] ?? '');`,
    `use(text.split('/', limit)[0] ?? '');`,
    `use(text.split(separator)[0] ?? '');`,
    `use(text?.split('/')[0] ?? '');`,
    `const parts = text.split('/'); parts.shift(); use(parts[0] ?? '');`,
    `const parts = text.split('/'); parts.length = 0; use(parts[0] ?? '');`,
    `const parts = text.split('/'); empty(parts); use(parts[0] ?? '');`,
    `const parts = text.split('/'); delete parts[0]; use(parts[0] ?? '');`,
    `const parts = text.split('/'); const same = parts; same.pop(); use(parts[0] ?? '');`,
    `const parts = text.split('/'); const held = { parts }; clear(held); use(parts[0] ?? '');`,
  ])('is counted when it can run: %s', (body) => {
    expect(armsLeft(`export const run = (text) => { ${body} };`)).toEqual([1, 0]);
  });

  it('counts every arm that ran, and the arms of other branches', () => {
    const source = `export const run = (text) => { use(text.split('/')[0] ?? ''); };`;
    expect(armsLeft(source, 3)).toEqual([1, 3]);
    const branchMap = { '0': { type: 'if', locations: [] } };
    const coverage = { b: { '0': [1, 0] }, branchMap };
    expect(withoutUnreachableFallbacks(coverage, source, FILE)).toBe(coverage);
    expect(withoutUnreachableFallbacks({}, source, FILE)).toEqual({});
    const unplaced = { b: { '0': [1, 0] }, branchMap: { '0': { type: 'binary-expr' } } };
    expect(withoutUnreachableFallbacks(unplaced, source, FILE).b).toEqual(unplaced.b);
    const uncounted = { branchMap: { '0': { type: 'binary-expr' } } };
    expect(withoutUnreachableFallbacks(uncounted, source, FILE)).toBe(uncounted);
  });

  it('drops every later arm of a chain', () => {
    const source = `text.split('/')[0] ??\n  other ??\n  '';`;
    const locations = [0, 'other', "'';"].map((at) =>
      spanAt(source, typeof at === 'number' ? at : source.indexOf(at)),
    );
    const branchMap = { '0': { type: 'binary-expr', locations } };
    const counted = withoutUnreachableFallbacks({ b: { '0': [1, 0, 0] }, branchMap }, source, FILE);
    expect(counted.b).toEqual({ '0': [1] });
  });
});

describe('requiredGroups', () => {
  it.each([
    ['(a)(b)?(c)*(d)+(e){2}(f){0,2}(g){0}', [0, 1, 4, 5]],
    ['(a|b)', [0, 1]],
    ['(a)|(b)', [0]],
    ['(?:(a)|b)(c)', [0, 2]],
    ['(?:(a))?(c)', [0, 2]],
    ['((a)(b)?)', [0, 1, 2]],
    ['(?!(a))(?<!(b))(?=(c))(?<=(d))', [0, 3, 4]],
    [String.raw`\((a)[()|](\d)[\])]\|`, [0, 1, 2]],
    ['(?<year>a)(?<month>b)?(?i:(c))', [0, 1, 'year', 3]],
    ['(a)??', [0]],
    [')(a)', [0, 1]],
  ])('%s', (pattern, expected) => {
    expect([...requiredGroups(pattern)]).toEqual(expected);
  });
});
