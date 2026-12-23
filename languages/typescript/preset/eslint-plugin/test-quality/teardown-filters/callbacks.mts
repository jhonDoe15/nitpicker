import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, chainOf } from '../../rules/typed/node-views.mts';

const TEARDOWNS = new Set(['after', 'afterAll', 'afterEach']);
const SETUPS = new Set(['before', 'beforeAll', 'beforeEach', 'it', 'test']);

function calledName(call: TSESTree.CallExpression): string | undefined {
  let callee =
    chainOf<TSESTree.Expression>(call.callee, (node) =>
      node.type === AST_NODE_TYPES.CallExpression ? node.callee : undefined,
    ).at(-1) ?? call.callee;
  if (callee.type === AST_NODE_TYPES.MemberExpression) {
    const { property, object } = callee;
    if (
      property.type === AST_NODE_TYPES.Identifier &&
      (TEARDOWNS.has(property.name) || SETUPS.has(property.name))
    ) {
      return property.name;
    }
    callee = object;
  }
  return callee.type === AST_NODE_TYPES.Identifier ? callee.name : undefined;
}

function passedTo(node: TSESTree.Node, names: ReadonlySet<string>): boolean {
  const isFunction =
    node.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node.type === AST_NODE_TYPES.FunctionDeclaration ||
    node.type === AST_NODE_TYPES.FunctionExpression;
  const call =
    isFunction && node.parent.type === AST_NODE_TYPES.CallExpression ? node.parent : undefined;
  const name = call === undefined ? undefined : calledName(call);
  return name !== undefined && names.has(name);
}

export function inSetup(node: TSESTree.Node): boolean {
  return ancestorsOf(node).some((ancestor) => passedTo(ancestor, SETUPS));
}

export function teardownOf(call: TSESTree.Node): TSESTree.Node | undefined {
  return ancestorsOf(call).find((ancestor) => passedTo(ancestor, TEARDOWNS));
}
