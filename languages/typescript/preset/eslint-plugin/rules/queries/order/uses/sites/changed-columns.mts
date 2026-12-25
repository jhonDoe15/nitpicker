import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import {
  isFunctionNode,
  resolveConstant,
  stringValue,
} from '../../../../analysis/constant-resolution.mts';
import { matches } from '../../../../lifecycles/shared/scopes.mts';
import {
  callName,
  staticKey,
  unwrapped,
  type Context,
} from '../../../../security/security-values.mts';
import { nameOf } from '../../../../typed/node-views.mts';
import { soleReturnedValue } from '../../../../typed/syntax-views.mts';
import type { QueryChain, Step } from '../../../query-chains.mts';

type Columns = readonly string[] | undefined;
type Part = { readonly columns: Columns; readonly next?: readonly TSESTree.Node[] };
export type Filtered = Pick<QueryChain, 'names' | 'steps'>;
export type Write = { readonly step: Step; readonly steps: readonly Step[] };
type Reader = (context: Context, node: TSESTree.Node) => Part;

const WHERE = 'where';
const FILTER_STEP = /where/iu;
const FIND_STEP = /^find/u;
const CONDITION_GROUPS = new Set<string | undefined>(['and', 'or', 'not', 'And', 'Or', 'Not']);
const CONDITION_KEYS = new Set<string | undefined>(['AND', 'OR', 'NOT', '$and', '$or', '$nor']);
const COMPARISONS = new Set<string | undefined>([
  'arrayContained',
  'arrayContains',
  'arrayOverlaps',
  'between',
  'eq',
  'gt',
  'gte',
  'ilike',
  'inArray',
  'isNotNull',
  'isNull',
  'like',
  'lt',
  'lte',
  'ne',
  'notBetween',
  'notIlike',
  'notInArray',
  'notLike',
]);
const COMPARISON_SIZE = 3;
const DATA_KEYS = new Set<string | undefined>(['data', '$set', '$unset', '$inc']);
const WORD = /[A-Za-z_]\w*/gu;
const UNREADABLE: Part = { columns: undefined };

function wordsOf(text: string): string[] {
  return [...text.matchAll(WORD)].map(([word]) => word.replaceAll('_', '').toLowerCase());
}

function collected(
  context: Context,
  start: readonly TSESTree.Node[],
  read: Reader,
): Set<string> | undefined {
  const pending = [...start];
  const columns = new Set<string>();
  for (const node of pending) {
    const part = read(context, node);
    if (part.columns === undefined) {
      return undefined;
    }
    for (const column of part.columns) {
      columns.add(column);
    }
    appendAll(
      pending,
      (part.next ?? []).filter((next) => !pending.includes(next)),
    );
  }
  return columns;
}

function resolved(context: Context, node: TSESTree.Node): TSESTree.Node {
  const value = node.type === AST_NODE_TYPES.SpreadElement ? node.argument : node;
  return unwrapped(resolveConstant(context, unwrapped(value)));
}

function returnedPart(fn: Parameters<typeof soleReturnedValue>[0]): Part {
  const returned = soleReturnedValue(fn);
  return returned === undefined ? UNREADABLE : { columns: [], next: [returned] };
}

function isNothing(node: TSESTree.Node): boolean {
  return (
    nameOf(node) === 'undefined' || (node.type === AST_NODE_TYPES.Literal && node.value === null)
  );
}

function choicePart(node: TSESTree.Node): Part | undefined {
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return { columns: [], next: [node.consequent, node.alternate] };
  }
  if (node.type === AST_NODE_TYPES.LogicalExpression) {
    return { columns: [], next: node.operator === '&&' ? [node.right] : [node.left, node.right] };
  }
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return { columns: [], next: node.elements.filter((element) => element !== null) };
  }
  return isNothing(node) ? { columns: [] } : undefined;
}

function conditionObject(context: Context, { properties }: TSESTree.ObjectExpression): Part {
  const [own, next] = [
    properties.filter((property) => !CONDITION_KEYS.has(staticKey(property))),
    properties.filter((property) => property.type === AST_NODE_TYPES.SpreadElement),
  ];
  const pairs = properties.filter((property) => property.type === AST_NODE_TYPES.Property);
  if (pairs.some((property) => staticKey(property) === undefined)) {
    return UNREADABLE;
  }
  const groups = pairs.filter((property) => CONDITION_KEYS.has(staticKey(property)));
  return {
    columns: own.flatMap((property) => wordsOf(context.sourceCode.getText(property))),
    next: [...next, ...groups.map((property) => property.value)],
  };
}

function conditionCall(context: Context, call: TSESTree.CallExpression): Part {
  const name = callName(call);
  if (CONDITION_GROUPS.has(name)) {
    return { columns: [], next: call.arguments };
  }
  const isBuilt =
    call.arguments.length === COMPARISON_SIZE &&
    stringValue(unwrapped(call.arguments[0])) !== undefined;
  return COMPARISONS.has(name) || isBuilt
    ? { columns: wordsOf(context.sourceCode.getText(call)) }
    : UNREADABLE;
}

function conditionPart(context: Context, node: TSESTree.Node): Part {
  const target = resolved(context, node);
  const text = context.sourceCode.getText(target);
  const choice = choicePart(target);
  if (choice !== undefined) {
    return choice;
  }
  if (isFunctionNode(target)) {
    return returnedPart(target);
  }
  if (target.type === AST_NODE_TYPES.ObjectExpression) {
    return conditionObject(context, target);
  }
  if (target.type === AST_NODE_TYPES.CallExpression) {
    return conditionCall(context, target);
  }
  const isText =
    stringValue(target) !== undefined ||
    target.type === AST_NODE_TYPES.TemplateLiteral ||
    target.type === AST_NODE_TYPES.TaggedTemplateExpression;
  return isText ? { columns: wordsOf(text) } : UNREADABLE;
}

function findConditions(context: Context, argument: TSESTree.Node): TSESTree.Node[] {
  const options = resolved(context, argument);
  const properties = options.type === AST_NODE_TYPES.ObjectExpression ? options.properties : [];
  return properties
    .filter((property) => property.type === AST_NODE_TYPES.Property)
    .filter((property) => staticKey(property) === WHERE)
    .map((property) => property.value);
}

function conditionsOf(context: Context, { name, call }: Step): readonly TSESTree.Node[] {
  if (matches(FIND_STEP, name)) {
    return call.arguments.flatMap((argument) => findConditions(context, argument));
  }
  const [first] = call.arguments;
  const isNamed = first !== undefined && stringValue(unwrapped(first)) !== undefined;
  const conditions = isNamed ? [first] : call.arguments;
  return matches(FILTER_STEP, name) ? conditions : [];
}

function filterColumns(context: Context, { steps, names }: Filtered): Set<string> | undefined {
  const own = new Set(steps.map(({ name }) => name));
  const isElsewhere = [...names].some((name) => matches(FILTER_STEP, name) && !own.has(name));
  return isElsewhere
    ? undefined
    : collected(
        context,
        steps.flatMap((step) => conditionsOf(context, step)),
        conditionPart,
      );
}

function dataObject(object: TSESTree.ObjectExpression): Part {
  const properties = object.properties.filter(
    (property) => property.type === AST_NODE_TYPES.Property,
  );
  const keys = object.properties.flatMap((property) => staticKey(property) ?? []);
  if (keys.length < object.properties.length) {
    return UNREADABLE;
  }
  const data = properties.filter((property) => DATA_KEYS.has(staticKey(property)));
  const isPlain = data.length === 0 && !keys.includes(WHERE);
  return {
    columns: isPlain ? keys.flatMap(wordsOf) : [],
    next: data.map((property) => property.value),
  };
}

function dataPart(context: Context, node: TSESTree.Node): Part {
  const target = resolved(context, node);
  if (isFunctionNode(target)) {
    return returnedPart(target);
  }
  const text = stringValue(target);
  if (text !== undefined) {
    return { columns: wordsOf(text) };
  }
  return target.type === AST_NODE_TYPES.ObjectExpression ? dataObject(target) : UNREADABLE;
}

function dataOf({ step, steps }: Write): readonly TSESTree.Node[] {
  const sets = steps.filter(({ name }) => name === 'set');
  if (sets.length > 0) {
    return sets.flatMap(({ call }) => call.arguments.slice(0, 1));
  }
  const [first, ...others] = step.call.arguments;
  const isColumn = first !== undefined && stringValue(unwrapped(first)) !== undefined;
  return others.length === 0 || isColumn ? step.call.arguments.slice(0, 1) : others.slice(0, 1);
}

/** Whether the update `write` may change a column that decides which rows the query finds. */
export function changesFilter(context: Context, query: Filtered, write: Write): boolean {
  const read = filterColumns(context, query);
  const data = dataOf(write);
  const changed = data.length === 0 ? undefined : collected(context, data, dataPart);
  return (
    read === undefined || changed === undefined || [...changed].some((column) => read.has(column))
  );
}
