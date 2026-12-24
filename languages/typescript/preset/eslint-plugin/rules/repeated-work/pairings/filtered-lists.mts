import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  calledMember,
  memberName,
  someNode,
} from '../../collections/costly-forms/repeated-runs.mts';
import { isWrittenMember } from '../../analysis/mutations/changed-uses.mts';
import { endsByLeaving } from '../../support/flow/guard-forms.mts';
import {
  ancestorsOf,
  depthFirst,
  outermostWrapper,
  variableNamed,
  type SourceCode,
} from '../../typed/node-views.mts';
import { calleeNameOf, enclosingFunction, unwrapped } from '../../typed/syntax-views.mts';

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

function alternatives(node: TSESTree.Node): TSESTree.Node[] {
  return node.type === AST_NODE_TYPES.LogicalExpression && node.operator === '||'
    ? [node.left, node.right]
    : [];
}

function lengthsDiffer(sourceCode: SourceCode, test: TSESTree.Node, lists: Lists): boolean {
  return [...depthFirst(test, alternatives)].some(
    (part) =>
      part.type === AST_NODE_TYPES.BinaryExpression &&
      ['!=', '!=='].includes(part.operator) &&
      measuresBoth(sourceCode, part, lists),
  );
}

type StatementList =
  TSESTree.BlockStatement | TSESTree.Program | TSESTree.StaticBlock | TSESTree.TSModuleBlock;

const STATEMENT_LISTS = new Set<string>([
  AST_NODE_TYPES.BlockStatement,
  AST_NODE_TYPES.Program,
  AST_NODE_TYPES.StaticBlock,
  AST_NODE_TYPES.TSModuleBlock,
]);

function isStatementList(node: TSESTree.Node | undefined): node is StatementList {
  return STATEMENT_LISTS.has(node?.type ?? '');
}

function statementsOf(parent: TSESTree.Node | undefined): readonly TSESTree.Statement[] {
  if (parent?.type === AST_NODE_TYPES.SwitchCase) {
    return parent.consequent;
  }
  return isStatementList(parent) ? parent.body : [];
}

export function statementsBefore(node: TSESTree.Node): readonly TSESTree.Statement[] {
  return [node, ...ancestorsOf(node)].flatMap((step) => {
    const siblings = statementsOf(step.parent);
    const at = siblings.findIndex((sibling) => sibling === step);
    return siblings.slice(0, Math.max(at, 0));
  });
}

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

function onlyReads(node: TSESTree.Node): boolean {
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

type Pair = readonly [TSESTree.Node, TSESTree.Node];

function lengthsChecked(sourceCode: SourceCode, pair: Pair, at: TSESTree.Node): boolean {
  const [left, right] = pair
    .map((side) => unwrapped(side))
    .map((name) =>
      name.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, name) : undefined,
    );
  if (left === undefined || right === undefined) {
    return false;
  }
  return statementsBefore(at).some(
    (statement) =>
      statement.type === AST_NODE_TYPES.IfStatement &&
      endsByLeaving(statement.consequent) &&
      lengthsDiffer(sourceCode, statement.test, [left, right]) &&
      !mayChange([left, right], statement),
  );
}

export function filteredOneSide(
  sourceCode: SourceCode,
  [first, second]: Pair,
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
  if (lengthsChecked(sourceCode, [first, second], at)) {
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
