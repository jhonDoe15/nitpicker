import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../rules/typed/node-views.mts';

const TEARDOWNS = new Set(['after', 'afterAll', 'afterEach']);
const SETUPS = new Set(['before', 'beforeAll', 'beforeEach', 'it', 'test']);

function calledName(call: TSESTree.CallExpression): string | undefined {
  let { callee } = call;
  while (callee.type === AST_NODE_TYPES.CallExpression) {
    ({ callee } = callee);
  }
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
  if (
    node.type !== AST_NODE_TYPES.ArrowFunctionExpression &&
    node.type !== AST_NODE_TYPES.FunctionDeclaration &&
    node.type !== AST_NODE_TYPES.FunctionExpression
  ) {
    return false;
  }
  if (node.parent?.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const name = calledName(node.parent);
  return name !== undefined && names.has(name);
}

export function inSetup(node: TSESTree.Node): boolean {
  return ancestorsOf(node).some((ancestor) => passedTo(ancestor, SETUPS));
}

export function teardownOf(call: TSESTree.Node): TSESTree.Node | undefined {
  return ancestorsOf(call).find((ancestor) => passedTo(ancestor, TEARDOWNS));
}
