import type { Member } from '../../source-facts/java-model.mts';
import {
  PARENTHESES as PARENTHESES_UNTYPED,
  balancedEnd as balancedEndUntyped,
} from '../../../../../../shared/source-text/brackets/balanced.mts';
import { statementPrefix } from '../../../../fix/recipes/shared/spans.mts';
import type { ClassTable, Located } from './class-lineage.mts';
import { outsideOverloads } from './play-one.mts';
import { listLength, parameterCount } from './type-text.mts';

export const PARENTHESES: readonly string[] = PARENTHESES_UNTYPED;
export const balancedEnd: (text: string, open: number, brackets: readonly string[]) => number =
  balancedEndUntyped;

const FIXED = /\b(?:static|private|final)\b/u;
const FINAL = /\bfinal\b/u;
const CALL =
  /^(?:((?:[A-Za-z_$][\w$]*\s*\.\s*)*[A-Za-z_$][\w$]*)\s*\.\s*)?([A-Za-z_$][\w$]*)\s*\(/u;

export type CallShape = {
  readonly name: string;
  readonly count: number;
  readonly receiver: string | undefined;
};

export function callShape(statement: string): CallShape | undefined {
  const call = CALL.exec(statement) ?? undefined;
  const name = call?.[2];
  if (call === undefined || name === undefined) {
    return undefined;
  }
  const close = balancedEnd(statement, call[0].length - 1, PARENTHESES);
  if (close !== statement.length - 1) {
    return undefined;
  }
  return {
    name,
    count: listLength(statement.slice(call[0].length, close), '([{', ')]}'),
    receiver: call[1]?.replaceAll(/\s/gu, ''),
  };
}

export function isClosedMember(
  classes: ClassTable,
  found: Located,
  { name, count }: { readonly name: string; readonly count: number },
  member: Member | undefined,
): member is Member {
  const lineage = classes.lineage(found);
  return (
    member !== undefined &&
    classes.declarations(found, name) === 1 &&
    (FIXED.test(member.header.slice(0, member.header.indexOf('('))) ||
      FINAL.test(statementPrefix(found.source.clean, found.type.start))) &&
    parameterCount(member.header) === count &&
    !lineage.ambiguous &&
    !classes.inherits(lineage, name) &&
    !outsideOverloads(lineage.outside, name)
  );
}
