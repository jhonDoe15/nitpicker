import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import type { TypedFacts as Facts } from '../../promises/cannot-reject.mts';
import { nameOf } from '../../typed/node-views.mts';
import { chainOf, depthFirst } from '../../../../../../../shared/traversal.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { isReference } from '../../typed/typescript-views.mts';
import { syntaxChildren } from '../../decided/syntax.mts';
import { plainText } from '../conditions.mts';

export type Lookup = {
  readonly receiver: TSESTree.Expression;
  readonly key: TSESTree.Node;
  readonly valueType: TypeScript.Type;
};

const MAPS = new Set(['Map', 'WeakMap', 'ReadonlyMap']);

export function unwrap(node: TSESTree.Node): TSESTree.Node {
  return chainOf<TSESTree.Node>(node, (current) =>
    current.type === AST_NODE_TYPES.ChainExpression ||
    current.type === AST_NODE_TYPES.TSNonNullExpression ||
    current.type === AST_NODE_TYPES.TSAsExpression
      ? current.expression
      : undefined,
  ).reduce((_outer, inner) => inner, node);
}

type MethodCall = {
  readonly call: TSESTree.CallExpression;
  readonly receiver: TSESTree.Expression;
  readonly first: TSESTree.Expression;
};

function methodCall(node: TSESTree.Node, name: string): MethodCall | undefined {
  const call = unwrap(node);
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const { callee } = call;
  const [first] = call.arguments;
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    nameOf(callee.property) === name &&
    first !== undefined &&
    first.type !== AST_NODE_TYPES.SpreadElement
    ? { call, receiver: callee.object, first }
    : undefined;
}

function mapValueType(scope: Facts, receiver: TSESTree.Node): TypeScript.Type | undefined {
  const { services } = scope;
  const checker = services.program.getTypeChecker();
  const type = checker.getNonNullableType(services.getTypeAtLocation(receiver));
  const name = type.getSymbol()?.getName();
  if (name === undefined || !MAPS.has(name) || !isReference(type)) {
    return undefined;
  }
  return checker.getTypeArguments(type)[1];
}

export function lookupOf(scope: Facts, node: TSESTree.Node): Lookup | undefined {
  const found = methodCall(node, 'get');
  if (found === undefined || found.call.arguments.length !== 1) {
    return undefined;
  }
  const { receiver, first: key } = found;
  const valueType = mapValueType(scope, receiver);
  return valueType === undefined ? undefined : { receiver, key, valueType };
}

export function boundLookup(scope: Facts, node: TSESTree.Node): Lookup | undefined {
  const target = unwrap(node);
  if (target.type !== AST_NODE_TYPES.Identifier) {
    return lookupOf(scope, target);
  }
  const definition = variableNamed(scope.sourceCode, target)?.defs.at(0);
  const declarator = definition?.node;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator && declarator.init !== null
    ? lookupOf(scope, declarator.init)
    : undefined;
}

function isStoreOf(
  scope: Facts,
  { receiver, first }: MethodCall,
  target: { readonly receiver: string; readonly key: string },
): boolean {
  return (
    plainText(receiver, scope.sourceCode) === target.receiver &&
    plainText(first, scope.sourceCode) === target.key
  );
}

export function storeCalls(
  scope: Facts,
  region: readonly TSESTree.Node[],
  lookup: Lookup,
): TSESTree.CallExpression[] {
  const target = {
    receiver: plainText(lookup.receiver, scope.sourceCode),
    key: plainText(lookup.key, scope.sourceCode),
  };
  const candidates = region.flatMap((root) => [...depthFirst<TSESTree.Node>(root, syntaxChildren)]);
  const stores: TSESTree.CallExpression[] = [];
  for (const candidate of candidates) {
    const found = methodCall(candidate, 'set');
    if (found !== undefined && found.call === candidate && isStoreOf(scope, found, target)) {
      stores.push(found.call);
    }
  }
  return stores;
}
