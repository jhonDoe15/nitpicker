import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainOf, depthFirst } from '../../../../../../../../shared/traversal.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import {
  calledMember,
  equalitySides,
  memberChain,
  memberName,
  memberNames,
  referencesName,
  returnedExpression,
  unwrapped,
} from '../repeated-runs.mts';

export type Comparison = {
  readonly keys: readonly string[];
  readonly compared: readonly TSESTree.Node[];
};

export type Item = {
  readonly keyOf: (node: TSESTree.Node) => string | undefined;
  readonly isUsedBy: (node: TSESTree.Node) => boolean;
};

const FLAG =
  /(?:^|\.)(?:(?:is|has)(?=[A-Z])\w+|active|checked|deleted|disabled|done|enabled|ok|selected|visible)$/u;

function comparesFlags(key: string, other: TSESTree.Node): boolean {
  const value = unwrapped(other);
  const name = value.type === AST_NODE_TYPES.MemberExpression ? memberName(value) : undefined;
  return FLAG.test(key) && name !== undefined && FLAG.test(name);
}

const KEY_STEPS = new Set([
  'getTime',
  'toISOString',
  'toLowerCase',
  'toString',
  'toUpperCase',
  'trim',
  'valueOf',
]);

function memberKeys(
  node: TSESTree.Node,
  isItem: (node: TSESTree.Node) => boolean,
): string[] | undefined {
  const chain = memberChain(node);
  const end = chain.findIndex(isItem);
  return end === -1 ? undefined : memberNames(chain.slice(0, end));
}

function isBareCall(node: TSESTree.Node): node is TSESTree.CallExpression {
  return node.type === AST_NODE_TYPES.CallExpression && node.arguments.length === 0;
}

function keyStep(node: TSESTree.Node): { name: string; on: TSESTree.Node } | undefined {
  const callee = isBareCall(node) ? calledMember(node) : undefined;
  const name = callee && memberName(callee);
  return callee && name !== undefined && KEY_STEPS.has(name)
    ? { name, on: unwrapped(callee.object) }
    : undefined;
}

function steppedKey(node: TSESTree.Node, plain: Item['keyOf']): string | undefined {
  const chain = chainOf<TSESTree.Node>(unwrapped(node), (current) => keyStep(current)?.on);
  const base = chain.at(-1);
  const key = base === undefined || isBareCall(base) ? undefined : plain(base);
  const steps = chain
    .slice(0, -1)
    .toReversed()
    .map((link) => `.${String(keyStep(link)?.name)}()`);
  return key === undefined ? undefined : `${key}${steps.join('')}`;
}

export function itemNamed(isItem: (node: TSESTree.Node) => boolean, usedName: string): Item {
  return {
    keyOf: (node) =>
      steppedKey(node, (value) => {
        const keys = memberKeys(value, isItem);
        return keys && keys.length > 0 ? keys.join('.') : undefined;
      }),
    isUsedBy: (node) => referencesName(node, usedName),
  };
}

type Named = { readonly path: string; readonly value: TSESTree.Node };

function namedValues(pattern: TSESTree.ObjectPattern, prefix: string): Named[] {
  return pattern.properties.flatMap((property) =>
    property.type === AST_NODE_TYPES.Property &&
    !property.computed &&
    property.key.type === AST_NODE_TYPES.Identifier
      ? [{ path: `${prefix}${property.key.name}`, value: property.value }]
      : [],
  );
}

function namesBelow({ path, value }: Named): Named[] {
  return value.type === AST_NODE_TYPES.ObjectPattern ? namedValues(value, `${path}.`) : [];
}

function patternBindings(pattern: TSESTree.ObjectPattern): Map<string, string> {
  const named = namedValues(pattern, '').flatMap((top) => [...depthFirst(top, namesBelow)]);
  return new Map(
    named.flatMap(({ path, value }): [string, string][] =>
      value.type === AST_NODE_TYPES.Identifier ? [[value.name, path]] : [],
    ),
  );
}

function destructured(pattern: TSESTree.ObjectPattern): Item {
  const bindings = patternBindings(pattern);
  function bound(node: TSESTree.Node): boolean {
    return node.type === AST_NODE_TYPES.Identifier && bindings.has(node.name);
  }
  return {
    keyOf: (node) =>
      steppedKey(node, (value) => {
        const root = memberChain(value).at(-1);
        const keys = memberKeys(value, bound);
        const key = root?.type === AST_NODE_TYPES.Identifier ? bindings.get(root.name) : undefined;
        return keys && key !== undefined ? [key, ...keys].join('.') : undefined;
      }),
    isUsedBy: (node) => [...bindings.keys()].some((name) => referencesName(node, name)),
  };
}

export function itemOf(binding: TSESTree.Node | undefined): Item | undefined {
  if (binding?.type === AST_NODE_TYPES.Identifier) {
    const { name } = binding;
    return itemNamed((node) => node.type === AST_NODE_TYPES.Identifier && node.name === name, name);
  }
  return binding?.type === AST_NODE_TYPES.ObjectPattern ? destructured(binding) : undefined;
}

export function isConstantValue(node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  return (
    value.type === AST_NODE_TYPES.Literal ||
    (value.type === AST_NODE_TYPES.TemplateLiteral && value.expressions.length === 0)
  );
}

function andSides(node: TSESTree.Node): TSESTree.Node[] {
  return node.type === AST_NODE_TYPES.LogicalExpression && node.operator === '&&'
    ? [unwrapped(node.left), unwrapped(node.right)]
    : [];
}

function conjuncts(node: TSESTree.Node): TSESTree.Node[] {
  return [...depthFirst<TSESTree.Node>(unwrapped(node), andSides)].filter(
    (part) => andSides(part).length === 0,
  );
}

function matchSides(
  item: Item,
  left: TSESTree.Node,
  right: TSESTree.Node,
): [string, TSESTree.Node] | undefined {
  const candidates: [string | undefined, TSESTree.Node][] = [
    [item.keyOf(left), right],
    [item.keyOf(right), left],
  ];
  const [key, other] =
    candidates.find(([found, side]) => found !== undefined && !item.isUsedBy(side)) ?? [];
  return key === undefined || other === undefined || isConstantValue(other)
    ? undefined
    : [key, other];
}

export function sidesComparison(
  item: Item,
  left: TSESTree.Node,
  right: TSESTree.Node,
): Comparison | undefined {
  const match = matchSides(item, left, right);
  return match && !comparesFlags(...match) ? { keys: [match[0]], compared: [match[1]] } : undefined;
}

export function comparisonIn(item: Item, expression: TSESTree.Node): Comparison | undefined {
  const matches = conjuncts(expression).map((part) => {
    const sides = equalitySides(part);
    return sides && matchSides(item, ...sides);
  });
  const found = matches.flatMap((match) => (match ? [match] : []));
  return found.length === matches.length && !found.every((match) => comparesFlags(...match))
    ? { keys: found.map(([key]) => key), compared: found.map(([, other]) => other) }
    : undefined;
}

export function callbackComparison(callback: TSESTree.Node): Comparison | undefined {
  const parameter =
    isFunction(callback) && callback.params.length > 0 ? callback.params[0] : undefined;
  const item = itemOf(parameter);
  const body = returnedExpression(callback);
  return item && body && comparisonIn(item, body);
}

export function isPlainComparison(callback: TSESTree.Node): boolean {
  if (!isFunction(callback) || callback.params[0]?.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const sides = equalitySides(returnedExpression(callback));
  return sides?.every((side) => unwrapped(side).type !== AST_NODE_TYPES.CallExpression) === true;
}
