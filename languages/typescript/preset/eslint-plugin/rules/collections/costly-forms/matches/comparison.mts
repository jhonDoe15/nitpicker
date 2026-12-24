import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunction } from '../../../typed/syntax-views.mts';
import {
  equalitySides,
  memberName,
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
  const value = unwrapped(node);
  if (isItem(value)) {
    return [];
  }
  if (value.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const inner = memberKeys(value.object, isItem);
  const name = memberName(value);
  return inner && name !== undefined ? [...inner, name] : undefined;
}

function steppedKey(node: TSESTree.Node, plain: Item['keyOf']): string | undefined {
  const value = unwrapped(node);
  if (value.type !== AST_NODE_TYPES.CallExpression || value.arguments.length > 0) {
    return plain(value);
  }
  const callee = unwrapped(value.callee);
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const step = memberName(callee);
  const inner =
    step !== undefined && KEY_STEPS.has(step) ? steppedKey(callee.object, plain) : undefined;
  return inner === undefined ? undefined : `${inner}.${String(step)}()`;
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

function patternBindings(pattern: TSESTree.ObjectPattern, prefix: string): [string, string][] {
  return pattern.properties.flatMap((property): [string, string][] => {
    if (property.type !== AST_NODE_TYPES.Property || property.computed) {
      return [];
    }
    const { key, value } = property;
    const name = key.type === AST_NODE_TYPES.Identifier ? key.name : undefined;
    if (name === undefined) {
      return [];
    }
    if (value.type === AST_NODE_TYPES.ObjectPattern) {
      return patternBindings(value, `${prefix}${name}.`);
    }
    return value.type === AST_NODE_TYPES.Identifier ? [[value.name, `${prefix}${name}`]] : [];
  });
}

function destructured(pattern: TSESTree.ObjectPattern): Item {
  const bindings = new Map(patternBindings(pattern, ''));
  const bound = (node: TSESTree.Node) =>
    node.type === AST_NODE_TYPES.Identifier && bindings.has(node.name);
  const rootOf = (node: TSESTree.Node): TSESTree.Node => {
    const value = unwrapped(node);
    return value.type === AST_NODE_TYPES.MemberExpression ? rootOf(value.object) : value;
  };
  return {
    keyOf: (node) =>
      steppedKey(node, (value) => {
        const root = rootOf(value);
        const keys = memberKeys(value, bound);
        const key = root.type === AST_NODE_TYPES.Identifier ? bindings.get(root.name) : undefined;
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

function conjuncts(node: TSESTree.Node): TSESTree.Node[] {
  const value = unwrapped(node);
  return value.type === AST_NODE_TYPES.LogicalExpression && value.operator === '&&'
    ? [...conjuncts(value.left), ...conjuncts(value.right)]
    : [value];
}

export function matchSides(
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

export function comparisonIn(item: Item, expression: TSESTree.Node): Comparison | undefined {
  const matches = conjuncts(expression).map((part) => {
    const sides = equalitySides(part);
    return sides && matchSides(item, ...sides);
  });
  const found = matches.flatMap((match) => (match ? [match] : []));
  return found.length === matches.length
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
