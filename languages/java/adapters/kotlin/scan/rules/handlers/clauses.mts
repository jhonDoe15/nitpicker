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
const THROWN_NEXT = /^[\s;]*throw\b/;

export function tryBlockBefore(code: string, catchIndex: number): Block | undefined {
  const close = code.slice(0, catchIndex).trimEnd().length - 1;
  if (code[close] !== '}') {
    return undefined;
  }
  const open = enclosingOpen(code, close);
  return /\btry\s*$/.test(code.slice(0, open)) ? { open, close } : undefined;
}

function follows(code: string, before: Handler, after: Handler): boolean {
  return code.slice(before.close + 1, after.index).trim() === '';
}

function joinedRun(
  start: Handler,
  others: readonly Handler[],
  isJoined: (last: Handler, next: Handler) => boolean,
): Handler[] {
  const run: Handler[] = [];
  for (const next of others) {
    if (!isJoined(run.at(-1) ?? start, next)) {
      break;
    }
    run.push(next);
  }
  return run;
}

export function clausesWith(handler: Handler, all: Handler[], code: string): Handler[] {
  const index = all.indexOf(handler);
  const earlier = joinedRun(handler, all.slice(0, index).toReversed(), (last, next) =>
    follows(code, next, last),
  );
  const later = joinedRun(handler, all.slice(index + 1), (last, next) => follows(code, last, next));
  return [...earlier.toReversed(), handler, ...later];
}

function answersAbsent(code: string, { open, close }: Handler): boolean {
  return ABSENT.test(code.slice(open + 1, close));
}

export function answersWrongType(code: string, handler: Handler, clauses: Handler[]): boolean {
  const tried = tryBlockBefore(code, present(clauses[0]).index);
  return (
    tried !== undefined &&
    (WRONG_TYPE.test(handler.type) || NO_VALUE.test(handler.type)) &&
    answersAbsent(code, handler) &&
    clauses.some((clause) => WRONG_TYPE.test(clause.type) && answersAbsent(code, clause)) &&
    PROBE.test(code.slice(tried.open + 1, tried.close))
  );
}

export function throwsAfterLogging(code: string, body: string, clauses: Handler[]): boolean {
  return body.trim() === '' && THROWN_NEXT.test(code.slice(present(clauses.at(-1)).close + 1));
}
