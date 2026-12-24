import { textOf } from '../../../../../../shared/values/readers.mts';
import { PAIR_SPLIT_DROPS_REST } from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import { lineAt, lineStart } from '../kotlin-source.mts';
import type { Ruled, Scanned } from '../typed/scan-shapes.mts';

const PAIR_MESSAGES = {
  [PAIR_SPLIT_DROPS_REST]:
    'Cut at the first separator: `text.substringBefore(":")` and `text.substringAfter(":")`, or ' +
    '`text.split(":", limit = 2)` and read both parts. `split(":")` returns every part, so `[1]` or a ' +
    'two-name destructuring keeps the second one and silently drops everything after the next separator, ' +
    'which is where a URL, a message with colons or a base64 `=` lives. A format that cannot hold the ' +
    'separator twice takes an exception.',
};

const BLANK_SPLIT = /\.\s*split\s*\(\s*(["']) *\1\s*\)/g;
const PAIR_SPLIT = /^\.\s*split\s*\(\s*(?:"[:=]"|':'|'=')\s*\)$/;
const SECOND_PART = /^\s*\??\[\s*1\s*\]/;
const STATEMENT_END = /^[ \t]*(?:\n|;|$)/;
const DESTRUCTURING = /\bva[lr]\s*\(\s*(_|[A-Za-z]\w*)\s*,\s*(_|[A-Za-z]\w*)\s*\)\s*=([^\n]*)$/;
const CLOCK_NAME = /^(?:h|m|s|hh|mm|ss|hours?|minutes?|mins?|seconds?|secs?|hrs?)$/i;
const CLOCK_SOURCE = /time|clock|duration|hhmm|ratio|aspect/i;
const COORDINATE_READ = /(?:coordinates?|\bgav)(?:\(\s*\))?\s*(?:!!|\?)?$/i;

function isClockPair({ names, receiver }: { names: string[]; receiver: string }): boolean {
  return names.some((name) => CLOCK_NAME.test(name)) || CLOCK_SOURCE.test(receiver);
}

function isCoordinateRead(receiver: string, split: string): boolean {
  return split.includes(':') && COORDINATE_READ.test(receiver);
}

function receiverBefore(code: string, index: number): string {
  return code.slice(lineStart(code, index), index);
}

function destructuredPair(
  code: string,
  index: number,
): { names: string[]; receiver: string } | undefined {
  const before = DESTRUCTURING.exec(receiverBefore(code, index));
  return before === null
    ? undefined
    : { names: [textOf(before[1]), textOf(before[2])], receiver: textOf(before[3]) };
}

export function pairSplits(scanned: Scanned): Ruled[] {
  const { code } = scanned;
  return [...code.matchAll(BLANK_SPLIT)].flatMap((match) => {
    const end = match.index + match[0].length;
    const split = scanned.source.slice(match.index, end);
    if (!PAIR_SPLIT.test(split)) {
      return [];
    }
    const rest = code.slice(end);
    const line = lineAt(code, lineStart(code, match.index));
    const indexed = SECOND_PART.test(rest);
    const pair = indexed ? undefined : destructuredPair(code, match.index);
    const receiver = indexed ? line.slice(0, line.indexOf(match[0])) : pair?.receiver;
    const coordinates = indexed && isCoordinateRead(code.slice(0, match.index), split);
    const reported =
      !coordinates &&
      (indexed || (pair !== undefined && STATEMENT_END.test(rest))) &&
      !isClockPair({ names: pair?.names ?? [], receiver: textOf(receiver) });
    return reported ? [{ rule: PAIR_SPLIT_DROPS_REST, offset: match.index }] : [];
  });
}

export const kotlinSourceRules = { messages: PAIR_MESSAGES, main: [pairSplits] };
