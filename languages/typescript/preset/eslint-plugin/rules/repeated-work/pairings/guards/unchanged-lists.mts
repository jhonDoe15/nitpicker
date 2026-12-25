import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isWrittenMember } from '../../../analysis/mutations/changed-uses.mts';
import { memberName } from '../../../collections/costly-forms/repeated-runs.mts';
import { outermostWrapper, type variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { calleeNameOf, enclosingFunction } from '../../../typed/syntax-views.mts';

const READING_STEPS = new Set(
  'at concat entries every filter find findIndex flatMap forEach includes indexOf join keys map reduce slice some toReversed toSorted values'.split(
    ' ',
  ),
);
const WRAPPERS = new Set<string>([
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
]);
export type Lists = readonly [Variable, Variable];
export type Variable = NonNullable<ReturnType<typeof variableNamed>>;

function readsMember(member: TSESTree.MemberExpression): boolean {
  if (isWrittenMember(member)) {
    return false;
  }
  const byKey =
    member.property.type === AST_NODE_TYPES.Literal && typeof member.property.value === 'string';
  if (member.computed && !byKey) {
    return true;
  }
  const name = String(memberName(member));
  const called =
    member.parent.type === AST_NODE_TYPES.CallExpression && member.parent.callee === member;
  return called ? READING_STEPS.has(name) : name === 'length';
}

const HANDING_ON = new Set<string>([AST_NODE_TYPES.ReturnStatement, AST_NODE_TYPES.SpreadElement]);

function isWalkedOrHandedOn(value: TSESTree.Node): boolean {
  const user = value.parent;
  return user?.type === AST_NODE_TYPES.ForOfStatement
    ? user.right === value
    : user !== undefined && HANDING_ON.has(user.type);
}

export function onlyReads(node: TSESTree.Node): boolean {
  const value = outermostWrapper(node, WRAPPERS);
  const user = value.parent;
  if (user?.type === AST_NODE_TYPES.MemberExpression) {
    return user.object === value && readsMember(user);
  }
  if (user?.type === AST_NODE_TYPES.CallExpression) {
    return calleeNameOf(user.callee) === 'zip';
  }
  return isWalkedOrHandedOn(value);
}

export function mayChange(lists: Lists, check: TSESTree.Node): boolean {
  const home = enclosingFunction(check);
  return lists
    .flatMap((list) => list.references)
    .some((reference) => {
      const { identifier } = reference;
      const later = identifier.range[0] >= check.range[1];
      const elsewhere = enclosingFunction(identifier) !== home;
      return (later || elsewhere) && (reference.isWrite() || !onlyReads(identifier));
    });
}
