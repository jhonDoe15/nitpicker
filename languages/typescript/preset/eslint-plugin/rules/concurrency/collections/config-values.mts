import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveConstant } from '../../analysis/constant-resolution.mts';
import { everyStep, type Step } from '../../analysis/steps/every-step.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import { isIdentifierNamed } from '../../typed/node-views.mts';
import { skipped } from '../io-origin.mts';

const { DefinitionType } = TSESLint.Scope;
const CONFIG_NAMES = new Set<string | undefined>(['config', 'configuration', 'configService']);
const TEXT_STEPS = new Set<string | undefined>([
  'split',
  'trim',
  'replace',
  'replaceAll',
  'toLowerCase',
  'toUpperCase',
]);
const READS = /^get(?:[A-Z]|$)/u;
const MAX_STEPS = 12;

function isConfigObject(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    const name = memberName(node);
    return CONFIG_NAMES.has(name) || (name === 'env' && isIdentifierNamed(node.object, 'process'));
  }
  return node.type === AST_NODE_TYPES.Identifier && CONFIG_NAMES.has(node.name);
}

function isJsonParse(callee: TSESTree.MemberExpression): boolean {
  return isIdentifierNamed(callee.object, 'JSON') && memberName(callee) === 'parse';
}

function callStep(call: TSESTree.CallExpression): Step<TSESTree.Node> {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  if (isJsonParse(callee)) {
    return call.arguments.slice(0, 1);
  }
  const owner = skipped(callee.object);
  const name = memberName(callee);
  const read = owner.type === AST_NODE_TYPES.CallExpression && READS.test(name ?? '');
  return isConfigObject(owner) || ((read || TEXT_STEPS.has(name)) && [owner]);
}

function identifierStep(context: Context, node: TSESTree.Identifier): Step<TSESTree.Node> {
  const resolved = resolveConstant(context, node);
  if (resolved !== node) {
    return [resolved];
  }
  const definition = findVariable(context, node, node.name)?.defs[0];
  const declarator = definition?.type === DefinitionType.Variable ? definition.node : undefined;
  return declarator?.id.type === AST_NODE_TYPES.ObjectPattern && declarator.init !== null
    ? [declarator.init]
    : false;
}

function configStep(context: Context, node: TSESTree.Node): Step<TSESTree.Node> {
  const target = skipped(node);
  if (isConfigObject(target)) {
    return true;
  }
  if (target.type === AST_NODE_TYPES.MemberExpression) {
    return [target.object];
  }
  if (target.type === AST_NODE_TYPES.CallExpression) {
    return callStep(target);
  }
  if (target.type === AST_NODE_TYPES.LogicalExpression && target.operator !== '&&') {
    return [target.left, target.right];
  }
  return target.type === AST_NODE_TYPES.Identifier
    ? identifierStep(context, target)
    : target.type === AST_NODE_TYPES.Literal;
}

export function isConfigValue(context: Context, target: TSESTree.Node): boolean {
  return (
    target.type !== AST_NODE_TYPES.Literal &&
    everyStep<TSESTree.Node>(target, MAX_STEPS, (node) => configStep(context, node))
  );
}
