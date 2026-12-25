import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, contains } from '../../rules/analysis/ancestry/ancestry.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';
import { lastOf } from '../../../../../../shared/lists/lists.mts';

const TEARDOWNS = new Set(['after', 'afterAll', 'afterEach']);
const SETUPS = new Set(['before', 'beforeAll', 'beforeEach', 'it', 'test']);
const ONCE_SETUPS = new Set(['before', 'beforeAll']);
const SUITES = new Set(['context', 'describe', 'suite']);

function calledName(call: TSESTree.CallExpression): string | undefined {
  const curried = chainOf<TSESTree.Expression>(call.callee, (node) =>
    node.type === AST_NODE_TYPES.CallExpression ? node.callee : undefined,
  );
  let callee = lastOf(curried, call.callee);
  if (callee.type === AST_NODE_TYPES.MemberExpression) {
    const { property, object } = callee;
    if (
      property.type === AST_NODE_TYPES.Identifier &&
      (TEARDOWNS.has(property.name) || SETUPS.has(property.name) || property.name === 'describe')
    ) {
      return property.name;
    }
    callee = object;
  }
  return callee.type === AST_NODE_TYPES.Identifier ? callee.name : undefined;
}

function isFunction(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node.type === AST_NODE_TYPES.FunctionDeclaration ||
    node.type === AST_NODE_TYPES.FunctionExpression
  );
}

function passedTo(node: TSESTree.Node, names: ReadonlySet<string>): boolean {
  const call =
    isFunction(node) && node.parent?.type === AST_NODE_TYPES.CallExpression
      ? node.parent
      : undefined;
  const name = call === undefined ? undefined : calledName(call);
  return name !== undefined && names.has(name);
}

export function inSetup(node: TSESTree.Node): boolean {
  return ancestorsOf(node).some((ancestor) => passedTo(ancestor, SETUPS));
}

function suiteOf(node: TSESTree.Node): TSESTree.Node | undefined {
  return ancestorsOf(node).find((ancestor) => passedTo(ancestor, SUITES));
}

function usesNodeTest(node: TSESTree.Node): boolean {
  const program = ancestorsOf(node).at(-1);
  return (
    program?.type === AST_NODE_TYPES.Program &&
    program.body.some(
      (statement) =>
        statement.type === AST_NODE_TYPES.ImportDeclaration &&
        statement.source.value === 'node:test',
    )
  );
}

export function setByOuterSetup(write: TSESTree.Node, teardown: TSESTree.Node): boolean {
  const above = ancestorsOf(write);
  const setup = above.find((ancestor) => passedTo(ancestor, ONCE_SETUPS));
  const own = suiteOf(teardown);
  if (setup === undefined || own === undefined) {
    return false;
  }
  const between = above.slice(0, above.indexOf(setup));
  if (between.some((ancestor) => ancestor.type === AST_NODE_TYPES.TryStatement)) {
    return false;
  }
  const outer = ancestorsOf(setup).find((ancestor) => isFunction(ancestor));
  if (outer === undefined) {
    return !usesNodeTest(setup);
  }
  return passedTo(outer, SUITES) && outer !== own && contains(outer, teardown);
}

export function teardownOf(call: TSESTree.Node): TSESTree.Node | undefined {
  return ancestorsOf(call).find((ancestor) => passedTo(ancestor, TEARDOWNS));
}
