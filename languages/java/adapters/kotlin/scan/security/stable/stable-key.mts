import {
  STABLE_NAME,
  WORD,
  namesSecret,
} from '../../../../../../../shared/rules/stable-keys/stable-key-names.mts';
import { closingIndex } from '../../kotlin-brackets.mts';
import type { Scanned } from '../../typed/scan-shapes.mts';
import type { Span } from '../../typed/rule-shapes.mts';
import { present } from '../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

const FUNCTION_HEAD = /\bfun\s+(?:<[^>]*>\s*)?(?:[\w<>?]+\.)?(\w+)\s*\(/g;
const CLASS_HEAD = /\b(?:class|object|interface)\s+(\w+)/g;
const RETURN_TYPE = /^:[\w.<>?, \t]*/;
const BRACKETS_AND_LINES = /[()[\]{}\n]/g;
const CONTINUED_BEFORE = /(?:[-=(,.&|+*/%?:<]|->)\s*$/;
const CONTINUED_AFTER = /^\s*(?:[.?:+&|]|as\s)/;
const NAME_BASED_UUID = /\bnameUUIDFromBytes\s*\(/g;
type Declared = Span & { readonly name: string };

function endsStatement(code: string, from: number, at: number): boolean {
  const before = code.slice(from, at);
  return (
    before.trim() !== '' &&
    !CONTINUED_BEFORE.test(before) &&
    !CONTINUED_AFTER.test(code.slice(at + 1))
  );
}

function expressionEnd(code: string, from: number): number {
  let depth = 0;
  for (const mark of code.slice(from).matchAll(BRACKETS_AND_LINES)) {
    const at = from + mark.index;
    const [char] = mark;
    depth += '([{'.includes(char) ? 1 : 0;
    depth -= ')]}'.includes(char) ? 1 : 0;
    const breaks = char === '\n' && depth === 0 && endsStatement(code, from, at);
    if (breaks || depth < 0) {
      return at;
    }
  }
  return code.length;
}

function bodyOpen(code: string, params: number): number {
  const rest = code.slice(params + 1).trimStart();
  const returnType = RETURN_TYPE.exec(rest)?.[0] ?? '';
  return code.length - rest.slice(returnType.length).trimStart().length;
}

function functionsIn(code: string): Declared[] {
  return [...code.matchAll(FUNCTION_HEAD)].flatMap((head) => {
    const open = bodyOpen(code, closingIndex(code, head.index + head[0].length - 1));
    const opener = code[open];
    if (opener !== '{' && opener !== '=') {
      return [];
    }
    const end = opener === '{' ? closingIndex(code, open) : expressionEnd(code, open + 1);
    return [{ name: present(head[1]), start: head.index, end }];
  });
}

function classNamesAround(code: string, offset: number): string[] {
  return [...code.matchAll(CLASS_HEAD)]
    .filter((head) => {
      const open = code.indexOf('{', head.index);
      const opens = open >= 0 && !code.slice(head.index, open).includes('\n');
      return opens && open < offset && offset < closingIndex(code, open);
    })
    .map((head) => present(head[1]));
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
  if (!(STABLE_NAME.test(around.name) || namesUuid(code, offset))) {
    return false;
  }
  const text = source.slice(around.start, around.end + 1);
  const words = [...present(text.match(WORD)), ...classNamesAround(code, offset)];
  return !namesSecret(words);
}
