import { UNSAFE_CAST_OPERATOR } from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import { inImport } from '../kotlin-source.mts';
import type { Ruled, Scanned } from '../typed/scan-shapes.mts';

const CAST_OPERATOR = /(?<![\w.$`])as(?![\w?$`])(?<target>\s*[\w.]+\??)?/g;
const NULL_WINDOW = 20;
const NULL_BEFORE = /\bnull\s*$/;
const ANY_OR_NULL = /^\s*(?:kotlin\.)?Any\?$/;

const CAST_MESSAGES = {
  [UNSAFE_CAST_OPERATOR]:
    'Narrow with an `is` check or `when` (a smart cast), or use `as?` and handle the null; `as` throws ClassCastException when the type is wrong. A test can use `assertIs<T>(value)`.',
};

export function unsafeCasts(scanned: Scanned): Ruled[] {
  return [...scanned.code.matchAll(CAST_OPERATOR)]
    .filter(({ index, groups }) => {
      if (inImport(scanned.code, index)) {
        return false;
      }
      const before = scanned.code.slice(Math.max(0, index - NULL_WINDOW), index);
      return !(NULL_BEFORE.test(before) || ANY_OR_NULL.test(groups?.['target'] ?? ''));
    })
    .map(({ index }) => ({ rule: UNSAFE_CAST_OPERATOR, offset: index }));
}

export const kotlinSourceRules = {
  messages: CAST_MESSAGES,
  main: [unsafeCasts],
  test: [unsafeCasts],
};
