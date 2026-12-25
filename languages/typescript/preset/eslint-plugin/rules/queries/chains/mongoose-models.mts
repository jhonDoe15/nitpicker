import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { initializerOf, type ModuleScope } from '../../database/orm/orm-modules.mts';
import { callName, memberName, staticKey, unwrapped } from '../../security/security-values.mts';
import { operandsOf } from '../../typed/syntax-views.mts';
import { expandedChain, type Step } from '../query-chains.mts';

const MONGOOSE = 'mongoose';
const OPAQUE_STEPS = new Set<string | undefined>(['setOptions', 'setQuery', 'merge', 'transform']);
const OPTIONS_INDEX = 2;

function createsModel({ bindings }: ModuleScope, node: TSESTree.Node): boolean {
  const call = unwrapped(node);
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = unwrapped(call.callee);
  if (callee.type === AST_NODE_TYPES.Identifier) {
    const binding = bindings.get(callee.name);
    return binding?.source === MONGOOSE && binding.imported === 'model';
  }
  return (
    callName(call) === 'model' && [...bindings.values()].some(({ source }) => source === MONGOOSE)
  );
}

function isModel(scope: ModuleScope, node: TSESTree.Node | undefined): boolean {
  const init = node && initializerOf(scope, node);
  return (
    init !== undefined &&
    [...operandsOf(init, '||'), ...operandsOf(init, '??')].some((operand) =>
      createsModel(scope, operand),
    )
  );
}

function isOrdered(names: ReadonlySet<string | undefined>): boolean {
  return names.has('sort') || [...OPAQUE_STEPS].some((name) => names.has(name));
}

export function unsortedModelPage(
  scope: ModuleScope,
  node: TSESTree.CallExpression,
): Step | undefined {
  const chain = expandedChain(scope.context, node, (root) => isModel(scope, root));
  if (chain === undefined || !isModel(scope, chain.root)) {
    return undefined;
  }
  const names = new Set([...chain.steps, ...chain.related].map(({ name }) => name));
  const isFind = chain.steps[0]?.name?.startsWith('find') === true || names.has('where');
  return isFind && !isOrdered(names) ? chain.steps.find(({ name }) => name === 'skip') : undefined;
}

function isModelFind(scope: ModuleScope, call: TSESTree.CallExpression): boolean {
  const callee = unwrapped(call.callee);
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(callee)?.startsWith('find') === true &&
    isModel(scope, unwrapped(callee.object))
  );
}

export function unsortedModelOption(
  scope: ModuleScope,
  call: TSESTree.CallExpression,
): TSESTree.Property | undefined {
  const options = unwrapped(call.arguments[OPTIONS_INDEX]);
  if (options?.type !== AST_NODE_TYPES.ObjectExpression || !isModelFind(scope, call)) {
    return undefined;
  }
  const keys = options.properties.map((property) => staticKey(property));
  const isOpen = keys.includes(undefined) || keys.includes('sort');
  const page = options.properties[keys.indexOf('skip')];
  return !isOpen && page?.type === AST_NODE_TYPES.Property ? page : undefined;
}
