import { present } from '../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { enclosingOpen } from '../../kotlin-source.mts';
import type { Block } from '../../typed/rule-shapes.mts';

export type Handler = { index: number; open: number; close: number; name: string; type: string };

const WRONG_TYPE = /^\s*(?:java\.lang\.|kotlin\.)?ClassCastException\s*$/;
const NO_VALUE = /^\s*(?:java\.lang\.|kotlin\.)?NullPointerException\s*$/;
const ABSENT = /^\s*(?:return(?:@\w+)?\s+)?(?:false|null|-\d+)\s*$/;
const PROBES = 'contains|containsKey|containsValue|containsAll|get|remove|indexOf|lastIndexOf';
const ACCESSORS = String.raw`(?:get[A-Z]\w*|delegate)\(\)`;
const RECEIVERS = String.raw`(?:(?:${ACCESSORS}|\w+)(?:\?|!!)?\.)*`;
const ARGUMENT = String.raw`\w+(?:\.\w+)*(?:\s+as\??\s+[\w.]+(?:<[\w\s,.*?<>]*>)?\??)?`;
const PROBE = new RegExp(
  String.raw`^\s*(?:return\s+)?(?:${RECEIVERS}(?:${PROBES})\(\s*${ARGUMENT}\)|${RECEIVERS}\w+\[${ARGUMENT}\]|\w+\s+!?in\s+\w+)\s*$`,
);
const THROWN_NEXT = /^\s*;?\s*throw\b/;
export function tryBlockBefore(code: string, catchIndex: number): Block | undefined {
  const close = code.slice(0, catchIndex).trimEnd().length - 1;
  if (code[close] !== '}') {
    return undefined;
  }
  const open = enclosingOpen(code, close);
  return /\btry\s*$/.test(code.slice(0, open)) ? { open, close } : undefined;
}

export function clausesWith(handler: Handler, all: Handler[], code: string): Handler[] {
  const joined = (before: Handler, after: Handler): boolean =>
    code.slice(before.close + 1, after.index).trim() === '';
  let first = all.indexOf(handler);
  let last = first;
  while (first > 0 && joined(present(all[first - 1]), present(all[first]))) {
    first -= 1;
  }
  while (last + 1 < all.length && joined(present(all[last]), present(all[last + 1]))) {
    last += 1;
  }
  return all.slice(first, last + 1);
}

export function answersWrongType(code: string, handler: Handler, clauses: Handler[]): boolean {
  const absent = ({ open, close }: Handler): boolean => ABSENT.test(code.slice(open + 1, close));
  const tried = tryBlockBefore(code, present(clauses[0]).index);
  return (
    tried !== undefined &&
    (WRONG_TYPE.test(handler.type) || NO_VALUE.test(handler.type)) &&
    absent(handler) &&
    clauses.some((clause) => WRONG_TYPE.test(clause.type) && absent(clause)) &&
    PROBE.test(code.slice(tried.open + 1, tried.close))
  );
}

export function throwsAfterLogging(code: string, body: string, clauses: Handler[]): boolean {
  return body.trim() === '' && THROWN_NEXT.test(code.slice(present(clauses.at(-1)).close + 1));
}
