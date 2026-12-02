import { afterCall, closingIndex, enclosingOpen, splitArguments } from '../kotlin-brackets.mts';
import type { Ruled, Scanned } from '../typed/scan-shapes.mts';

const NAMES =
  'resolve|find|lookup|search|locate|compute|calculate|derive|infer|evaluate|analy[sz]e|collect|query|render|normalize|canonicali[sz]e|digest|describe';
const COSTLY_CALL = new RegExp(
  String.raw`(?<![\w.?!])((?:[A-Za-z_]\w*(?:\s*[?!])*\s*\.\s*)*)(?:${NAMES})(?:[A-Z_0-9]\w*)?\s*\(`,
  'g',
);
const TEST = /^\s*(?:(?:!=|==)\s*null\b|\??\.\s*(?:isPresent|isEmpty)\b(?:\s*\(\s*\))?)/;
const NOT_SETTLED = /\w\s*\(|\+\+|--|[{}]|->/;
const CHAIN_NEXT = /^\s*(?:&&|\|\|)/;
const ELSE = /^\s*else\b/;

type Call = { start: number; end: number; text: string };

function callsIn(scanned: Scanned, from: number, to: number): Call[] {
  const { code, source } = scanned;
  return [...code.slice(from, to).matchAll(COSTLY_CALL)].flatMap((match) => {
    const start = from + match.index;
    const open = start + match[0].length - 1;
    const { parts, close } = splitArguments(code, open);
    const settled = parts.length > 0 && !NOT_SETTLED.test(code.slice(open + 1, close));
    return settled && close < to + 1
      ? [{ start, end: close + 1, text: source.slice(start, close + 1).replaceAll(/\s/g, '') }]
      : [];
  });
}

function lineEnd(code: string, from: number): number {
  return from + code.slice(from).search(/[\n;]|$/);
}

function branchEnd(code: string, from: number): number {
  const brace = /^\s*\{/.exec(code.slice(from));
  return brace === null ? lineEnd(code, from) : closingIndex(code, from + brace[0].length - 1) + 1;
}

function guardedRegions(code: string, testEnd: number): [number, number][] {
  const paren = enclosingOpen(code, testEnd, '(');
  if (paren === -1) {
    return CHAIN_NEXT.test(code.slice(testEnd)) ? [[testEnd, lineEnd(code, testEnd)]] : [];
  }
  const close = closingIndex(code, paren);
  const regions: [number, number][] = CHAIN_NEXT.test(code.slice(testEnd))
    ? [[testEnd, close]]
    : [];
  if (/\bif\s*$/.test(code.slice(0, paren))) {
    const thenEnd = branchEnd(code, close + 1);
    regions.push([close + 1, thenEnd]);
    const otherwise = ELSE.exec(code.slice(thenEnd));
    if (otherwise !== null) {
      const from = thenEnd + otherwise[0].length;
      regions.push([from, branchEnd(code, from)]);
    }
  }
  return regions;
}

function testedRegions(code: string, call: Call): [number, number][] {
  if (afterCall(code, call.end) !== call.end) {
    return [];
  }
  const test = TEST.exec(code.slice(call.end));
  return test === null ? [] : guardedRegions(code, call.end + test[0].length);
}

function repeatsOf(scanned: Scanned, first: Call): number[] {
  return testedRegions(scanned.code, first).flatMap(([from, to]) =>
    callsIn(scanned, from, to)
      .filter((again) => again.text === first.text)
      .map((again) => again.start),
  );
}

export function repeatedCalls(scanned: Scanned): Ruled[] {
  const offsets = new Set(
    callsIn(scanned, 0, scanned.code.length).flatMap((first) => repeatsOf(scanned, first)),
  );
  return [...offsets].sort((a, b) => a - b).map((offset) => ({ rule: 'RepeatedCall', offset }));
}
