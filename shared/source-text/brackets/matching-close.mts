const BRACKETS: ReadonlyMap<string, string> = new Map([
  ['()', String.raw`[()]`],
  [')(', String.raw`[()]`],
  ['{}', String.raw`[{}]`],
  ['[]', String.raw`[[\]]`],
  ['<>', '[<>]'],
]);

export function balancedAt(text: string, start: number, pair: string): number {
  const source = BRACKETS.get(pair);
  if (source === undefined) {
    return -1;
  }
  const brackets = new RegExp(source, 'gu');
  brackets.lastIndex = start;
  let depth = 0;
  for (const match of text.matchAll(brackets)) {
    depth += match[0] === pair[0] ? 1 : -1;
    if (depth === 0) {
      return match.index;
    }
  }
  return -1;
}

export function matchingClose(text: string, open: number, pair = '()'): number {
  return text[open] === pair[0] ? balancedAt(text, open, pair) : -1;
}
