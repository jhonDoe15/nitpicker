import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  STABLE_NAME,
  WORD,
  namesSecret,
} from '../../../../../../../../shared/rules/stable-keys/stable-key-names.mts';
import { isFunction } from '../../../typed/syntax-views.mts';

function keyName(key: TSESTree.Node): string | undefined {
  return key.type === AST_NODE_TYPES.Identifier ? key.name : undefined;
}

function functionName(fn: TSESTree.Node): string | undefined {
  if (fn.type === AST_NODE_TYPES.FunctionDeclaration) {
    return fn.id?.name;
  }
  const holder = fn.parent;
  if (holder?.type === AST_NODE_TYPES.VariableDeclarator) {
    return keyName(holder.id);
  }
  return holder?.type === AST_NODE_TYPES.Property ||
    holder?.type === AST_NODE_TYPES.MethodDefinition ||
    holder?.type === AST_NODE_TYPES.PropertyDefinition
    ? keyName(holder.key)
    : undefined;
}

const DIGEST_CALLS = new Set(['createHash', 'hash', 'digest']);

function isDigestCall(node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const { callee } = node;
  const name =
    callee.type === AST_NODE_TYPES.MemberExpression ? keyName(callee.property) : keyName(callee);
  return name !== undefined && DIGEST_CALLS.has(name);
}

function declaredName(node: TSESTree.Node): string | undefined {
  switch (node.type) {
    case AST_NODE_TYPES.ClassDeclaration:
    case AST_NODE_TYPES.ClassExpression:
    case AST_NODE_TYPES.VariableDeclarator:
      return node.id === null ? undefined : keyName(node.id);
    case AST_NODE_TYPES.Property:
    case AST_NODE_TYPES.MethodDefinition:
    case AST_NODE_TYPES.PropertyDefinition:
      return keyName(node.key);
    default:
      return isFunction(node) ? functionName(node) : undefined;
  }
}

function namesAround(node: TSESTree.Node): string[] {
  const names: string[] = [];
  for (let current: TSESTree.Node | undefined = node; current; current = current.parent) {
    names.push(declaredName(current) ?? '');
  }
  return names;
}

export function derivesStableKey(sourceCode: TSESLint.SourceCode, node: TSESTree.Node): boolean {
  if (!isDigestCall(node)) {
    return false;
  }
  let current: TSESTree.Node | undefined = node.parent ?? undefined;
  while (current !== undefined && !(isFunction(current) && functionName(current) !== undefined)) {
    current = current.parent ?? undefined;
  }
  if (current === undefined || !STABLE_NAME.test(functionName(current) ?? '')) {
    return false;
  }
  const text = sourceCode.getText(current);
  return !namesSecret([...(text.match(WORD) ?? []), ...namesAround(current)]);
}
