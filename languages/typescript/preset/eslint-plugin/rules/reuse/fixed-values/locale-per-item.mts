import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  isFunctionNode,
  resolveConstant,
} from '../../analysis/constant-resolution.mts';
import { isStartupFunction } from '../../async/async-contexts.mts';
import { memberName, staticKey, type Context } from '../../security/security-values.mts';
import { ancestorsOf } from '../../typed/node-views.mts';
import { constantList } from '../constant-arguments.mts';
import { enclosingFunction } from '../kinds/per-call.mts';
import { repeaterOf } from '../repeats/loops.mts';

export type PerItem = { readonly method: string; readonly formatter: string };

const DATE_METHODS = new Set<string | undefined>(['toLocaleDateString', 'toLocaleTimeString']);
const LOCALE_METHODS = new Set<string | undefined>([
  'toLocaleString',
  'localeCompare',
  ...DATE_METHODS,
]);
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
const NUMBER_OPTIONS = new Set([
  'style',
  'currency',
  'currencyDisplay',
  'currencySign',
  'unit',
  'unitDisplay',
  'notation',
  'compactDisplay',
  'signDisplay',
  'useGrouping',
  'minimumIntegerDigits',
  'minimumFractionDigits',
  'maximumFractionDigits',
  'minimumSignificantDigits',
  'maximumSignificantDigits',
  'roundingMode',
  'roundingPriority',
  'roundingIncrement',
  'trailingZeroDisplay',
  'numberingSystem',
  'calendar',
  'localeMatcher',
  'formatMatcher',
  'sensitivity',
  'numeric',
  'ignorePunctuation',
  'usage',
  'caseFirst',
  'collation',
]);

function keysOf(options: TSESTree.ObjectExpression): string[] {
  return options.properties.flatMap((entry) => {
    if (entry.type !== AST_NODE_TYPES.Property) {
      return [];
    }
    const key = staticKey(entry);
    return key === undefined ? [] : [key];
  });
}

function optionsOf(context: Context, call: TSESTree.CallExpression, method: string) {
  const options = call.arguments[method === 'localeCompare' ? 2 : 1];
  if (options === undefined || options.type === AST_NODE_TYPES.SpreadElement) {
    return undefined;
  }
  const value = resolveConstant(context, options);
  return value.type === AST_NODE_TYPES.ObjectExpression &&
    keysOf(value).some((key) => DATE_OPTIONS.has(key) || NUMBER_OPTIONS.has(key)) &&
    constantList(context, [value])
    ? value
    : undefined;
}

function formatterOf(method: string, options: TSESTree.ObjectExpression): string {
  if (method === 'localeCompare') {
    return 'Intl.Collator';
  }
  const date = keysOf(options).some((key) => DATE_OPTIONS.has(key));
  return date || DATE_METHODS.has(method) ? 'Intl.DateTimeFormat' : 'Intl.NumberFormat';
}

function isDeclaredIn(
  context: Context,
  name: TSESTree.Identifier,
  repeater: TSESTree.Node,
): boolean {
  const declared = findVariable(context, name, name.name)?.defs.at(0)?.name;
  return declared !== undefined && ancestorsOf(declared).includes(repeater);
}

function dependsOnItem(context: Context, locale: TSESTree.Node, repeater: TSESTree.Node): boolean {
  switch (locale.type) {
    case AST_NODE_TYPES.Literal:
      return false;
    case AST_NODE_TYPES.ArrayExpression:
      return locale.elements.some(
        (element) => element === null || dependsOnItem(context, element, repeater),
      );
    case AST_NODE_TYPES.MemberExpression:
      return locale.computed || dependsOnItem(context, locale.object, repeater);
    case AST_NODE_TYPES.Identifier:
      return isDeclaredIn(context, locale, repeater);
    default:
      return true;
  }
}

function runsAgain(context: Context, entry: TSESTree.Node): boolean {
  const owner = enclosingFunction(entry);
  return owner !== undefined && !isStartupFunction(context, owner);
}

function localeMethod(callee: TSESTree.Node): string | undefined {
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return undefined;
  }
  const method = memberName(callee);
  return LOCALE_METHODS.has(method) ? method : undefined;
}

function sameForEveryItem(
  context: Context,
  call: TSESTree.CallExpression,
  locale: TSESTree.Node,
): boolean {
  const repeater = repeaterOf(context, call);
  return (
    repeater !== undefined &&
    !dependsOnItem(context, locale, repeater.scope) &&
    runsAgain(context, repeater.entry)
  );
}

export function localePerItem(
  context: Context,
  call: TSESTree.CallExpression,
): PerItem | undefined {
  const method = localeMethod(call.callee);
  if (method === undefined) {
    return undefined;
  }
  const options = optionsOf(context, call, method);
  const locale = call.arguments[method === 'localeCompare' ? 1 : 0];
  if (options === undefined || locale === undefined || !sameForEveryItem(context, call, locale)) {
    return undefined;
  }
  return { method, formatter: formatterOf(method, options) };
}
