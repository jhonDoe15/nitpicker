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
