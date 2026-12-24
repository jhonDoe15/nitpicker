import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  isFunctionNode,
  resolveConstant,
} from '../../analysis/constant-resolution.mts';
import { boundVariable, isStartupFunction } from '../../async/async-contexts.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import { ancestorsOf } from '../../typed/node-views.mts';
import { constantList } from '../constant-arguments.mts';
import { enclosingFunction, type FunctionNode } from '../kinds/per-call.mts';

export type PerItem = { readonly method: string; readonly formatter: string };

const NUMBER_OR_DATE = 'toLocaleString';
const DATE_METHODS = new Set(['toLocaleDateString', 'toLocaleTimeString']);
const DATE_OPTIONS = new Set([
  'dateStyle',
  'timeStyle',
  'weekday',
  'era',
  'year',
  'month',
  'day',
  'dayPeriod',
  'hour',
  'minute',
  'second',
  'fractionalSecondDigits',
  'timeZone',
  'timeZoneName',
  'hour12',
  'hourCycle',
]);
const ITERATIONS = new Set([
  'map',
  'flatMap',
  'forEach',
  'filter',
  'reduce',
  'reduceRight',
  'some',
  'every',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
]);
const SORTS = new Set(['sort', 'toSorted']);
const LOOPS = new Set<string>([
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
]);
const SHORT_LIST = 20;

function optionsOf(context: Context, call: TSESTree.CallExpression, method: string) {
  const options = call.arguments[method === 'localeCompare' ? 2 : 1];
  if (options === undefined || options.type === AST_NODE_TYPES.SpreadElement) {
    return undefined;
  }
  const value = resolveConstant(context, options);
  return value.type === AST_NODE_TYPES.ObjectExpression &&
    value.properties.length > 0 &&
    constantList(context, [value])
    ? value
    : undefined;
}

function formatterOf(method: string, options: TSESTree.ObjectExpression): string {
  if (method === 'localeCompare') {
    return 'Intl.Collator';
  }
  const date = options.properties.some(
    (entry) =>
      entry.type === AST_NODE_TYPES.Property &&
      entry.key.type === AST_NODE_TYPES.Identifier &&
      DATE_OPTIONS.has(entry.key.name),
  );
  return date || DATE_METHODS.has(method) ? 'Intl.DateTimeFormat' : 'Intl.NumberFormat';
}

function isShortList(context: Context, list: TSESTree.Node): boolean {
  const value = resolveConstant(context, list);
  return (
    value.type === AST_NODE_TYPES.ArrayExpression &&
    value.elements.length <= SHORT_LIST &&
    value.elements.every((element) => element?.type !== AST_NODE_TYPES.SpreadElement)
  );
}

function isShortLength(node: TSESTree.Node | undefined): boolean {
  return (
    node?.type === AST_NODE_TYPES.ObjectExpression &&
    node.properties.some(
      (entry) =>
        entry.type === AST_NODE_TYPES.Property &&
        entry.key.type === AST_NODE_TYPES.Identifier &&
        entry.key.name === 'length' &&
        entry.value.type === AST_NODE_TYPES.Literal &&
        typeof entry.value.value === 'number' &&
        entry.value.value <= SHORT_LIST,
    )
  );
}

function iteratedBy(context: Context, fn: FunctionNode): boolean {
  const call = fn.parent;
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    call.callee.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return false;
  }
  const method = memberName(call.callee) ?? '';
  const [first, second] = call.arguments;
  const { object } = call.callee;
  if (method === 'from' && object.type === AST_NODE_TYPES.Identifier && object.name === 'Array') {
    return second === fn && !isShortLength(first) && !isShortList(context, first ?? fn);
  }
  return (
    first === fn && (SORTS.has(method) || ITERATIONS.has(method)) && !isShortList(context, object)
  );
}

function sortOf(context: Context, fn: FunctionNode): TSESTree.Node | undefined {
  for (const { identifier } of boundVariable(context, fn)?.references ?? []) {
    const call = identifier.parent;
    if (
      call?.type === AST_NODE_TYPES.CallExpression &&
      call.callee.type === AST_NODE_TYPES.MemberExpression &&
      SORTS.has(memberName(call.callee) ?? '') &&
      call.arguments[0] === identifier
    ) {
      return call;
    }
  }
  return undefined;
}

function loopsOver(context: Context, loop: TSESTree.Node, child: TSESTree.Node): boolean {
  if (loop.type === AST_NODE_TYPES.ForOfStatement) {
    return child === loop.body && !isShortList(context, loop.right);
  }
  if (loop.type === AST_NODE_TYPES.ForInStatement) {
    return child === loop.body;
  }
  return loop.type !== AST_NODE_TYPES.ForStatement || child !== loop.init;
}

type Repeater = { readonly scope: TSESTree.Node; readonly entry: TSESTree.Node };

function repeaterOf(context: Context, node: TSESTree.Node): Repeater | undefined {
  let child = node;
  let repeater: Repeater | undefined;
  for (const current of ancestorsOf(node)) {
    if (LOOPS.has(current.type) && loopsOver(context, current, child)) {
      repeater = { scope: current, entry: current };
    }
    if (isFunctionNode(current)) {
      const entry = iteratedBy(context, current) ? current.parent : sortOf(context, current);
      if (entry === undefined) {
        return repeater;
      }
      repeater = { scope: current, entry };
    }
    child = current;
  }
  return repeater;
}

function dependsOnItem(context: Context, locale: TSESTree.Node, repeater: TSESTree.Node): boolean {
  if (locale.type === AST_NODE_TYPES.Literal) {
    return false;
  }
  if (locale.type === AST_NODE_TYPES.ArrayExpression) {
    return locale.elements.some(
      (element) => element === null || dependsOnItem(context, element, repeater),
    );
  }
  if (locale.type === AST_NODE_TYPES.MemberExpression && !locale.computed) {
    return dependsOnItem(context, locale.object, repeater);
  }
  if (locale.type !== AST_NODE_TYPES.Identifier) {
    return true;
  }
  const declared = findVariable(context, locale, locale.name)?.defs.at(0)?.name;
  return declared !== undefined && ancestorsOf(declared).includes(repeater);
}

function runsAgain(context: Context, entry: TSESTree.Node): boolean {
  const owner = enclosingFunction(entry);
  return owner !== undefined && !isStartupFunction(context, owner);
}

export function localePerItem(
  context: Context,
  call: TSESTree.CallExpression,
): PerItem | undefined {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return undefined;
  }
  const method = memberName(callee) ?? '';
  if (method !== NUMBER_OR_DATE && method !== 'localeCompare' && !DATE_METHODS.has(method)) {
    return undefined;
  }
  const options = optionsOf(context, call, method);
  const locale = call.arguments[method === 'localeCompare' ? 1 : 0];
  const repeater = options === undefined ? undefined : repeaterOf(context, call);
  if (
    options === undefined ||
    locale === undefined ||
    locale.type === AST_NODE_TYPES.SpreadElement ||
    repeater === undefined ||
    dependsOnItem(context, locale, repeater.scope) ||
    !runsAgain(context, repeater.entry)
  ) {
    return undefined;
  }
  return { method, formatter: formatterOf(method, options) };
}
