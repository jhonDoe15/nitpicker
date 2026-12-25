import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../shared/lists/lists.mts';
import {
  referencesOf,
  isFunctionNode,
  stringValue,
} from '../../../analysis/constant-resolution.mts';
import { matches } from '../../../lifecycles/shared/scopes.mts';
import {
  memberName,
  staticKey,
  unwrapped,
  type Context,
} from '../../../security/security-values.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { enclosingFunction } from '../../../typed/syntax-views.mts';
import { chainSteps, nextStep, outermostCall, type Step } from '../../query-chains.mts';
import { outerOf } from '../../result-uses.mts';
import { isReturned, mapsToId } from './sites/returned-rows.mts';
import { changesFilter, type Filtered, type Write } from './sites/changed-columns.mts';
import { repositoryOf, tableName } from './table-names.mts';

const ROWS = 'rows';
const ROW = 'row';
const IDS = 'ids';
const ID = 'id';

type Mode = typeof ROWS | typeof ROW | typeof IDS | typeof ID;
type Held = { readonly node: TSESTree.Node; readonly mode: Mode };
type MaybeNode = TSESTree.Node | undefined;
type Bound = { readonly pattern: MaybeNode; readonly mode: Mode };
type Batch = {
  readonly context: Context;
  readonly table: string;
  readonly query: Filtered;
  readonly home: TSESTree.Node | undefined;
};

const ELEMENT_OF: Record<Mode, Mode> = { [ROWS]: ROW, [IDS]: ID, [ROW]: ROW, [ID]: ID };
const UPDATE = 'update';
const LOOPS = new Set<string>([
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.WhileStatement,
]);
const UPDATES = new Set<string | undefined>([
  UPDATE,
  'updateMany',
  'updateManyAndReturn',
  'updateTable',
]);
const TABLE_WRITES = new Set<string | undefined>(['deleteFrom', 'updateTable']);
const NAMED_WRITES = new Set<string | undefined>(['delete', UPDATE]);
const MODEL_WRITES = new Set<string | undefined>([
  'delete',
  'deleteMany',
  'del',
  'destroy',
  'softDelete',
  UPDATE,
  'updateMany',
  'updateManyAndReturn',
]);
const ENTITY_WRITES = new Set<string | undefined>(['remove', 'softRemove']);
const OTHER_ROWS =
  /^(?:data|set|create|values|ne|\$ne|\$nin|not|not[A-Z]\w*|whereNot\w*|NOT|Not)$/u;
const OTHER_ROWS_OPERATORS = new Set<string | undefined>(['not in', '!=', '<>']);
const ID_SELECTION = /\bid\b/u;

function writesNamedTable({ name }: Step, steps: readonly Step[]): boolean {
  return (
    TABLE_WRITES.has(name) ||
    (NAMED_WRITES.has(name) && steps.some((step) => step.name === 'where'))
  );
}

function writtenTables(step: Step, steps: readonly Step[], mode: Mode): MaybeNode[] {
  const [table] = step.call.arguments;
  const root = repositoryOf(step.object) ?? chainSteps(step.object).root;
  if (mode === ROWS || mode === ROW) {
    return ENTITY_WRITES.has(step.name) ? [root] : [];
  }
  return [
    ...(writesNamedTable(step, steps) ? [table] : []),
    ...(MODEL_WRITES.has(step.name) ? [root] : []),
  ];
}

type Taken = { readonly call: TSESTree.CallExpression; readonly write: Write };

function writeOf(call: TSESTree.CallExpression, table: string, mode: Mode): Write | undefined {
  const { steps } = chainSteps(outermostCall(call));
  const step = steps.find((candidate) =>
    writtenTables(candidate, steps, mode).some((written) => tableName(written) === table),
  );
  return step && { step, steps };
}

function usesUp({ context, query }: Batch, write: Write): boolean {
  return !UPDATES.has(write.step.name) || changesFilter(context, query, write);
}

function takesOtherRows(call: TSESTree.CallExpression): boolean {
  const callee = unwrapped(call.callee);
  const name = callee.type === AST_NODE_TYPES.MemberExpression ? memberName(callee) : undefined;
  const plain = callee.type === AST_NODE_TYPES.Identifier ? callee.name : name;
  return (
    matches(OTHER_ROWS, plain) ||
    call.arguments.some((argument) => OTHER_ROWS_OPERATORS.has(stringValue(unwrapped(argument))))
  );
}

function isNewData(call: TSESTree.CallExpression): boolean {
  const { steps } = chainSteps(outermostCall(call));
  const step = steps.find((other) => other.call === call);
  return step?.name === UPDATE && steps.some(({ name }) => name?.startsWith('where') === true);
}

function leavesExpression(node: TSESTree.Node): boolean {
  return node.type.endsWith('Statement') || node.type === AST_NODE_TYPES.VariableDeclarator;
}

function isExcluded(node: TSESTree.Node): boolean {
  return (
    leavesExpression(node) ||
    (node.type === AST_NODE_TYPES.Property && matches(OTHER_ROWS, staticKey(node))) ||
    (node.type === AST_NODE_TYPES.UnaryExpression && node.operator === '!') ||
    (node.type === AST_NODE_TYPES.CallExpression && takesOtherRows(node))
  );
}

function writeTaking(
  parent: TSESTree.Node,
  child: TSESTree.Node,
  { table, mode }: Pick<Batch, 'table'> & Pick<Held, 'mode'>,
): Taken | undefined {
  const isArgument = parent.type === AST_NODE_TYPES.CallExpression && parent.callee !== child;
  const write = isArgument ? writeOf(parent, table, mode) : undefined;
  return isArgument && write !== undefined ? { call: parent, write } : undefined;
}

function isConsumed(batch: Batch, { node, mode }: Held): boolean {
  const path = [node];
  for (const child of path) {
    const { parent } = child;
    if (parent === undefined || isExcluded(parent)) {
      return false;
    }
    const taken = writeTaking(parent, child, { table: batch.table, mode });
    if (taken !== undefined) {
      return !isNewData(taken.call) && usesUp(batch, taken.write);
    }
    path.push(parent);
  }
  return false;
}

function idPattern(pattern: TSESTree.ObjectPattern): MaybeNode {
  return pattern.properties.find((property) => staticKey(property) === ID)?.value;
}

function innerPatterns({ pattern, mode }: Bound): readonly Bound[] {
  if (pattern?.type === AST_NODE_TYPES.ArrayPattern) {
    return pattern.elements
      .filter((element) => element !== null)
      .map((element) => ({ pattern: element, mode: ELEMENT_OF[mode] }));
  }
  return pattern?.type === AST_NODE_TYPES.ObjectPattern && mode === ROW
    ? [{ pattern: idPattern(pattern), mode: ID }]
    : [];
}

function patternHeld(context: Context, start: MaybeNode, startMode: Mode): Held[] {
  const pending: Bound[] = [{ pattern: start, mode: startMode }];
  const held: Held[] = [];
  for (const { pattern, mode } of pending) {
    const references =
      pattern?.type === AST_NODE_TYPES.Identifier
        ? referencesOf(context, pattern, pattern.name)
        : [];
    const later = references.filter((reference) => reference.init !== true);
    appendAll(
      held,
      later.map(({ identifier }) => ({ node: identifier, mode })),
    );
    appendAll(pending, innerPatterns({ pattern, mode }));
  }
  return held;
}

function callbackHeld(context: Context, call: TSESTree.CallExpression, mode: Mode): Held[] {
  const [callback] = call.arguments;
  if (!isFunctionNode(callback)) {
    return [];
  }
  const elements = patternHeld(context, callback.params[0], ELEMENT_OF[mode]);
  return mode === ROWS && mapsToId(callback) ? [...elements, { node: call, mode: IDS }] : elements;
}

function memberHeld(context: Context, member: TSESTree.MemberExpression, held: Held): Held[] {
  if (held.mode === ROW) {
    return memberName(member) === ID ? [{ node: member, mode: ID }] : [];
  }
  if (member.computed) {
    return [{ node: member, mode: ELEMENT_OF[held.mode] }];
  }
  const call = nextStep(held.node);
  return call === undefined ? [] : callbackHeld(context, call, held.mode);
}

function loopPattern({ left, right }: TSESTree.ForOfStatement, site: TSESTree.Node): MaybeNode {
  return right === site && left.type === AST_NODE_TYPES.VariableDeclaration
    ? left.declarations[0].id
    : undefined;
}

function isMemberOf(
  parent: TSESTree.Node | undefined,
  object: TSESTree.Node,
): parent is TSESTree.MemberExpression {
  return parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === object;
}

function nextHeld(context: Context, held: Held): Held[] {
  const site = outerOf(held.node);
  const { parent } = site;
  if (parent?.type === AST_NODE_TYPES.AwaitExpression) {
    return [{ ...held, node: parent }];
  }
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator) {
    return patternHeld(context, parent.id, held.mode);
  }
  if (parent?.type === AST_NODE_TYPES.ForOfStatement) {
    return patternHeld(context, loopPattern(parent, site), ELEMENT_OF[held.mode]);
  }
  return isMemberOf(parent, site) ? memberHeld(context, parent, held) : [];
}

function startsOf(
  context: Context,
  query: TSESTree.CallExpression,
  steps: readonly Step[],
): Held[] {
  if (steps.at(-1)?.name === 'pluck') {
    return [{ node: query, mode: IDS }];
  }
  const selected = steps
    .filter(({ name }) => name === 'select')
    .flatMap(({ call }) => call.arguments);
  const [only] = selected;
  const isIdList =
    only !== undefined &&
    selected.length === 1 &&
    ID_SELECTION.test(context.sourceCode.getText(only));
  const rows: Held = { node: query, mode: ROWS };
  return isIdList ? [rows, { node: query, mode: IDS }] : [rows];
}

function homeOf(query: TSESTree.CallExpression, table: string): TSESTree.Node | undefined {
  const home = enclosingFunction(query);
  const parent = home?.parent;
  const isCondition =
    parent?.type === AST_NODE_TYPES.CallExpression && writeOf(parent, table, IDS) !== undefined;
  return isCondition ? enclosingFunction(parent) : home;
}

function isRepeated(query: TSESTree.CallExpression): boolean {
  const ancestors = ancestorsOf(query);
  const end = ancestors.findIndex((ancestor) => isFunctionNode(ancestor));
  return ancestors.slice(0, end).some((ancestor) => LOOPS.has(ancestor.type));
}

type Page = {
  readonly query: TSESTree.CallExpression;
  readonly filtered: Filtered;
  readonly table: string | undefined;
  readonly isSingle: boolean;
};

/** Whether the rows of the page are only read to delete or change them, so the next page has other rows. */
export function isUsedUpBatch(context: Context, page: Page): boolean {
  const { query, filtered, table, isSingle } = page;
  if (table === undefined || (isSingle && !isRepeated(query))) {
    return false;
  }
  const batch = { context, table, query: filtered, home: homeOf(query, table) };
  const pending = startsOf(context, query, chainSteps(query).steps);
  let isConsumedLater = false;
  for (const held of pending) {
    if ((held.mode === ROWS || held.mode === ROW) && isReturned(batch.home, held.node)) {
      return false;
    }
    isConsumedLater ||= isConsumed(batch, held);
    appendAll(pending, nextHeld(context, held));
  }
  return isConsumedLater;
}
