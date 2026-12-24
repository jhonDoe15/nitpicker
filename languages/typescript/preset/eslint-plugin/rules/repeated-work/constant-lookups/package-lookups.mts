import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';
import { unwrapped } from '../../typed/syntax-views.mts';

const LOOKUP_FUNCTIONS = new Set(['createRequire', 'findPackageJSON']);

function isImportMeta(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.MetaProperty &&
    node.meta.name === 'import' &&
    node.property.name === 'meta'
  );
}

function isRequireSource(node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  if (value.type === AST_NODE_TYPES.Identifier) {
    return value.name === 'require';
  }
  return (
    isImportMeta(value) ||
    (value.type === AST_NODE_TYPES.CallExpression && nameOf(value.callee) === 'createRequire')
  );
}

function calleeName(callee: TSESTree.Node): string | undefined {
  const value = unwrapped(callee);
  return value.type === AST_NODE_TYPES.MemberExpression && !value.computed
    ? nameOf(value.property)
    : nameOf(value);
}

export function isPackageLookup(call: TSESTree.CallExpression): boolean {
  const callee = unwrapped(call.callee);
  const name = String(calleeName(callee));
  if (name === 'resolve') {
    return callee.type === AST_NODE_TYPES.MemberExpression && isRequireSource(callee.object);
  }
  const { parent } = call;
  return (
    LOOKUP_FUNCTIONS.has(name) &&
    !(
      parent.type === AST_NODE_TYPES.MemberExpression &&
      parent.object === call &&
      nameOf(parent.property) === 'resolve'
    )
  );
}

export function lookupInputs(call: TSESTree.CallExpression): TSESTree.Node[] {
  const callee = unwrapped(call.callee);
  const receiver =
    callee.type === AST_NODE_TYPES.MemberExpression ? unwrapped(callee.object) : undefined;
  return [
    ...call.arguments,
    ...(receiver?.type === AST_NODE_TYPES.CallExpression ? receiver.arguments : []),
  ];
}
