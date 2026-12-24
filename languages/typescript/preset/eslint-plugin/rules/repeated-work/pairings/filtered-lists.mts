import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  calledMember,
  memberName,
  someNode,
} from '../../collections/costly-forms/repeated-runs.mts';
import { variableNamed, type SourceCode } from '../../typed/node-views.mts';
import { calleeNameOf, isFunction, unwrapped } from '../../typed/syntax-views.mts';

const KEEPING_STEPS = new Set(['map', 'slice', 'toReversed', 'toSorted']);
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
const HANDING_ON = new Set<string>([AST_NODE_TYPES.ReturnStatement, AST_NODE_TYPES.SpreadElement]);
const LEAVING = new Set<string>([
  AST_NODE_TYPES.BreakStatement,
  AST_NODE_TYPES.ContinueStatement,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ThrowStatement,
]);

function sourceOf(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node {
  const value = unwrapped(node);
  if (value.type !== AST_NODE_TYPES.Identifier) {
    return value;
  }
  const definition = variableNamed(sourceCode, value)?.defs[0];
  const declarator = definition?.node;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.parent.kind === 'const' &&
    declarator.init !== null
    ? unwrapped(declarator.init)
    : value;
}

export function filterOf(
  sourceCode: SourceCode,
  node: TSESTree.Node,
): TSESTree.CallExpression | undefined {
  const pending = [sourceOf(sourceCode, node)];
  for (const value of pending) {
    if (value.type !== AST_NODE_TYPES.CallExpression) {
      return undefined;
    }
    const member = calledMember(value);
    const name = member === undefined ? undefined : memberName(member);
    if (name === 'filter') {
      return value;
    }
    if (member === undefined || !KEEPING_STEPS.has(name ?? '')) {
      return undefined;
    }
    pending.push(sourceOf(sourceCode, member.object));
  }
  return undefined;
}

function initializerReads(
  sourceCode: SourceCode,
  node: TSESTree.Node,
  other: TSESTree.Node,
): boolean {
  const value = unwrapped(node);
  const name = unwrapped(other);
  if (value.type !== AST_NODE_TYPES.Identifier || name.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const declarator = variableNamed(sourceCode, value)?.defs[0]?.node;
  return (
    declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.init !== null &&
    someNode(
      declarator.init,
      (child) => child.type === AST_NODE_TYPES.Identifier && child.name === name.name,
    )
  );
}

function derivedFrom(sourceCode: SourceCode, first: TSESTree.Node, second: TSESTree.Node): boolean {
  return initializerReads(sourceCode, first, second) || initializerReads(sourceCode, second, first);
}

function filterText(sourceCode: SourceCode, call: TSESTree.CallExpression): string {
  return call.arguments
    .map((argument) => sourceCode.getText(argument).replaceAll(/\s+/gu, ''))
    .join();
}

export function leaves(statement: TSESTree.Statement): boolean {
  const last = statement.type === AST_NODE_TYPES.BlockStatement ? statement.body.at(-1) : statement;
  return last !== undefined && LEAVING.has(last.type);
}

export type Lists = readonly [Variable, Variable];
type Variable = NonNullable<ReturnType<typeof variableNamed>>;

function measured(sourceCode: SourceCode, side: TSESTree.Node): Variable | undefined {
  const value = unwrapped(side);
  return value.type === AST_NODE_TYPES.MemberExpression &&
    memberName(value) === 'length' &&
    value.object.type === AST_NODE_TYPES.Identifier
    ? variableNamed(sourceCode, value.object)
    : undefined;
}

function measuresBoth(
  sourceCode: SourceCode,
  test: TSESTree.BinaryExpression,
  [first, second]: Lists,
): boolean {
  const left = measured(sourceCode, test.left);
  const right = measured(sourceCode, test.right);
  return (left === first && right === second) || (left === second && right === first);
}

function lengthsDiffer(sourceCode: SourceCode, test: TSESTree.Node, lists: Lists): boolean {
  if (test.type === AST_NODE_TYPES.LogicalExpression) {
    return (
      test.operator === '||' &&
      (lengthsDiffer(sourceCode, test.left, lists) || lengthsDiffer(sourceCode, test.right, lists))
    );
  }
  return (
    test.type === AST_NODE_TYPES.BinaryExpression &&
    ['!=', '!=='].includes(test.operator) &&
    measuresBoth(sourceCode, test, lists)
  );
}

export function statementsBefore(node: TSESTree.Node): readonly TSESTree.Node[] {
  const { parent } = node;
  if (!parent) {
    return [];
  }
  const siblings: readonly TSESTree.Node[] =
    parent.type === AST_NODE_TYPES.BlockStatement ||
    parent.type === AST_NODE_TYPES.Program ||
    parent.type === AST_NODE_TYPES.StaticBlock ||
    parent.type === AST_NODE_TYPES.TSModuleBlock
      ? parent.body
      : parent.type === AST_NODE_TYPES.SwitchCase
        ? parent.consequent
        : [];
  return [...siblings.slice(0, Math.max(siblings.indexOf(node), 0)), ...statementsBefore(parent)];
}

function written(member: TSESTree.MemberExpression): boolean {
  const user = member.parent;
  return (
    (user.type === AST_NODE_TYPES.AssignmentExpression && user.left === member) ||
    user.type === AST_NODE_TYPES.UpdateExpression ||
    (user.type === AST_NODE_TYPES.UnaryExpression && user.operator === 'delete')
  );
}

function readsMember(member: TSESTree.MemberExpression): boolean {
  if (written(member)) {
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

function isPassedOn(user: TSESTree.Node): boolean {
  return HANDING_ON.has(user.type) || (WRAPPERS.has(user.type) && onlyReads(user));
}

function onlyReads(node: TSESTree.Node): boolean {
  const user = node.parent;
  switch (user?.type) {
    case AST_NODE_TYPES.MemberExpression:
      return user.object === node && readsMember(user);
    case AST_NODE_TYPES.CallExpression:
      return calleeNameOf(user.callee) === 'zip';
    case AST_NODE_TYPES.ForOfStatement:
      return user.right === node;
    default:
      return user !== undefined && isPassedOn(user);
  }
}

function functionAround(node: TSESTree.Node): TSESTree.Node | undefined {
  const { parent } = node;
  if (!parent) {
    return undefined;
  }
  return isFunction(parent) ? parent : functionAround(parent);
}

export function mayChange(lists: Lists, check: TSESTree.Node): boolean {
  const home = functionAround(check);
  return lists
    .flatMap((list) => list.references)
    .some((reference) => {
      const { identifier } = reference;
      const later = identifier.range[0] >= check.range[1];
      const elsewhere = functionAround(identifier as TSESTree.Node) !== home;
      return (
        (later || elsewhere) && (reference.isWrite() || !onlyReads(identifier as TSESTree.Node))
      );
    });
}

function lengthsChecked(
  sourceCode: SourceCode,
  first: TSESTree.Node,
  second: TSESTree.Node,
  at: TSESTree.Node,
): boolean {
  const names = [unwrapped(first), unwrapped(second)];
  const [left, right] = names.map((name) =>
    name.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, name) : undefined,
  );
  if (left === undefined || right === undefined) {
    return false;
  }
  return statementsBefore(at).some(
    (statement) =>
      statement.type === AST_NODE_TYPES.IfStatement &&
      leaves(statement.consequent) &&
      lengthsDiffer(sourceCode, statement.test, [left, right]) &&
      !mayChange([left, right], statement),
  );
}

export function filteredOneSide(
  sourceCode: SourceCode,
  first: TSESTree.Node,
  second: TSESTree.Node,
  at: TSESTree.Node,
): TSESTree.Node | undefined {
  if (derivedFrom(sourceCode, first, second)) {
    return undefined;
  }
  const firstFilter = filterOf(sourceCode, first);
  const secondFilter = filterOf(sourceCode, second);
  if (firstFilter !== undefined && secondFilter !== undefined) {
    const same = filterText(sourceCode, firstFilter) === filterText(sourceCode, secondFilter);
    return same ? undefined : first;
  }
  if (lengthsChecked(sourceCode, first, second, at)) {
    return undefined;
  }
  if (firstFilter !== undefined) {
    return first;
  }
  return secondFilter === undefined ? undefined : second;
}

const TABLE_NAME = /^[A-Z][A-Z\d_]*$/u;

export function isFixedTable(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  return (
    (value.type === AST_NODE_TYPES.Identifier && TABLE_NAME.test(value.name)) ||
    sourceOf(sourceCode, value).type === AST_NODE_TYPES.ArrayExpression
  );
}
