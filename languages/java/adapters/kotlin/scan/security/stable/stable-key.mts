import { closingIndex } from '../../kotlin-brackets.mts';
import type { Scanned } from '../../typed/scan-shapes.mts';
import type { Span } from '../../typed/rule-shapes.mts';

const FUNCTION_HEAD = /\bfun\s+(?:<[^>]*>\s*)?(?:[\w<>?]+\.)?(\w+)\s*\(/g;
const CLASS_HEAD = /\b(?:class|object|interface)\s+(\w+)[^{}\n]*\{/g;
const BODY_START = /^\)?\s*(?::\s*[\w.<>?, ]+?)?\s*([{=])/;
const CONTINUED_BEFORE = /(?:[-=(,.&|+*/%?:<]|->)\s*$/;
const CONTINUED_AFTER = /^\s*(?:[.?:+&|]|as\s)/;
const STABLE_NAME = /cache_?key|shard|partition|bucket|dedup|stable_?id/i;
const NAME_BASED_UUID = /\bnameUUIDFromBytes\s*\(/g;
const WORD = /[A-Za-z_]\w*/g;
const SECRET_WORD = new RegExp(
  [
    'pass|pwd|^pw|pw$|^pin|pin$|pin.?code|hmac|encrypt|master.?key|secret|token|credential',
    'api_?key|private_?key|salt|signature|session|nonce|otp|authori|authentic',
  ].join('|'),
  'i',
);

interface Declared extends Span {
  readonly name: string;
}

function expressionEnd(code: string, from: number): number {
  let depth = 0;
  let seen = false;
  for (const [index, char] of [...code.slice(from)].entries()) {
    const at = from + index;
    depth += '([{'.includes(char) ? 1 : 0;
    depth -= ')]}'.includes(char) ? 1 : 0;
    seen ||= char.trim() !== '';
    const breaks =
      char === '\n' &&
      seen &&
      depth === 0 &&
      !CONTINUED_BEFORE.test(code.slice(from, at)) &&
      !CONTINUED_AFTER.test(code.slice(at + 1));
    if (breaks || depth < 0) {
      return at;
    }
  }
  return code.length;
}

function functionsIn(code: string): Declared[] {
  return [...code.matchAll(FUNCTION_HEAD)].flatMap((head) => {
    const params = closingIndex(code, head.index + head[0].length - 1);
    const body = BODY_START.exec(code.slice(params));
    if (body === null) {
      return [];
    }
    const open = params + body[0].length - 1;
    const end = body[1] === '{' ? closingIndex(code, open) : expressionEnd(code, open + 1);
    return [{ name: head[1] ?? '', start: head.index, end }];
  });
}

function classNamesAround(code: string, offset: number): string[] {
  return [...code.matchAll(CLASS_HEAD)]
    .filter((head) => {
      const open = head.index + head[0].length - 1;
      return open < offset && offset < closingIndex(code, open);
    })
    .map((head) => head[1] ?? '');
}

function namesUuid(code: string, offset: number): boolean {
  return [...code.matchAll(NAME_BASED_UUID)].some((call) => {
    const open = call.index + call[0].length - 1;
    return open < offset && offset < closingIndex(code, open);
  });
}

export function derivesStableKey(scanned: Scanned, offset: number): boolean {
  const { code, source } = scanned;
  const around = functionsIn(code)
    .filter(({ start, end }) => start <= offset && offset <= end)
    .at(-1);
  if (around === undefined) {
    return false;
  }
  if (!STABLE_NAME.test(around.name) && !namesUuid(code, offset)) {
    return false;
  }
  const text = source.slice(around.start, around.end + 1);
  const words = [...(text.match(WORD) ?? []), ...classNamesAround(code, offset)];
  return !words.some((word) => SECRET_WORD.test(word));
}
