import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  STABLE_NAME,
  WORD,
  namesSecret,
} from '../../../../../../../../shared/rules/stable-keys/stable-key-names.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../../typed/syntax-views.mts';

function keyName(key: TSESTree.Node): string | undefined {
  return key.type === AST_NODE_TYPES.Identifier ? key.name : undefined;
}

type Keyed = TSESTree.Property | TSESTree.MethodDefinition | TSESTree.PropertyDefinition;

function isKeyed(node: TSESTree.Node): node is Keyed {
  return (
    node.type === AST_NODE_TYPES.Property ||
    node.type === AST_NODE_TYPES.MethodDefinition ||
    node.type === AST_NODE_TYPES.PropertyDefinition
  );
}

function functionName(fn: TSESTree.Node): string | undefined {
  if (fn.type === AST_NODE_TYPES.FunctionDeclaration) {
    return fn.id?.name;
  }
  const holder = fn.parent;
  if (holder?.type === AST_NODE_TYPES.VariableDeclarator) {
    return keyName(holder.id);
  }
  return holder !== undefined && isKeyed(holder) ? keyName(holder.key) : undefined;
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
  if (
    node.type === AST_NODE_TYPES.ClassDeclaration ||
    node.type === AST_NODE_TYPES.ClassExpression ||
    node.type === AST_NODE_TYPES.VariableDeclarator
  ) {
    return node.id === null ? undefined : keyName(node.id);
  }
  if (isKeyed(node)) {
    return keyName(node.key);
  }
  return isFunction(node) ? functionName(node) : undefined;
}

function namesAround(node: TSESTree.Node): string[] {
  return [node, ...ancestorsOf(node)].map((current) => declaredName(current) ?? '');
}

export function derivesStableKey(sourceCode: TSESLint.SourceCode, node: TSESTree.Node): boolean {
  if (!isDigestCall(node)) {
    return false;
  }
  const current = ancestorsOf(node).find(
    (ancestor) => isFunction(ancestor) && functionName(ancestor) !== undefined,
  );
  if (current === undefined || !STABLE_NAME.test(String(functionName(current)))) {
    return false;
  }
  const words = [...sourceCode.getText(current).matchAll(WORD)].map(([word]) => word);
  return !namesSecret([...words, ...namesAround(current)]);
}
