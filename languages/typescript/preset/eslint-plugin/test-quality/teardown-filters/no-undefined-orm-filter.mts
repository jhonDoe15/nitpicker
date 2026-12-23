import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, contains } from '../../rules/typed/node-views.mts';
import { type Context, filteredNames } from './filtered-names.mts';
import { guarded } from './guards.mts';

const BULK_WRITES = new Set(['deleteMany', 'updateMany']);
const TEARDOWNS = new Set(['afterAll', 'afterEach']);

type Callback =
  TSESTree.ArrowFunctionExpression | TSESTree.FunctionDeclaration | TSESTree.FunctionExpression;

function isFunction(node: TSESTree.Node): node is Callback {
  return (
    node.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node.type === AST_NODE_TYPES.FunctionDeclaration ||
    node.type === AST_NODE_TYPES.FunctionExpression
  );
}

function isHook(call: TSESTree.Node): boolean {
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const named =
    call.callee.type === AST_NODE_TYPES.MemberExpression ? call.callee.property : call.callee;
  return named.type === AST_NODE_TYPES.Identifier && TEARDOWNS.has(named.name);
}

function bulkWrite(
  call: TSESTree.CallExpression,
): { method: string; argument: TSESTree.ObjectExpression } | undefined {
  const { callee } = call;
  const [argument] = call.arguments;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    callee.property.type !== AST_NODE_TYPES.Identifier ||
    !BULK_WRITES.has(callee.property.name) ||
    callee.object.type !== AST_NODE_TYPES.MemberExpression ||
    argument?.type !== AST_NODE_TYPES.ObjectExpression
  ) {
    return undefined;
  }
  return { method: callee.property.name, argument };
}

function unsetUntilLater(variable: TSESLint.Scope.Variable, teardown: TSESTree.Node): boolean {
  const [definition, ...more] = variable.defs;
  if (
    more.length > 0 ||
    definition?.type !== 'Variable' ||
    definition.parent.kind === 'const' ||
    definition.node.init !== null ||
    definition.node.id !== definition.name ||
    contains(teardown, definition.node)
  ) {
    return false;
  }
  const home = ancestorsOf(definition.node).find((node) => isFunction(node));
  const writes = variable.references.filter((reference) => reference.isWrite());
  return (
    writes.length > 0 &&
    writes.every(
      (write) =>
        ancestorsOf(write.identifier).find((node) => isFunction(node)) !== home &&
        !contains(teardown, write.identifier),
    )
  );
}

function check(context: Context, call: TSESTree.CallExpression): void {
  const write = bulkWrite(call);
  if (write === undefined) {
    return;
  }
  const teardown = ancestorsOf(call).find(
    (node) => isFunction(node) && node.parent !== undefined && isHook(node.parent),
  );
  if (teardown === undefined) {
    return;
  }
  for (const { node, variable } of filteredNames(context, write.argument)) {
    if (unsetUntilLater(variable, teardown) && !guarded(variable, call, teardown)) {
      context.report({
        node,
        messageId: 'unsetFilter',
        data: { name: node.name, method: write.method },
      });
    }
  }
}

export const rule: TSESLint.RuleModule<'unsetFilter'> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Report a teardown bulk write filtered by a value that is still unset when setup fails.',
    },
    schema: [],
    messages: {
      unsetFilter:
        '`{{name}}` has no value until a setup step or a test assigns it. If that fails, this ' +
        'teardown still runs, the client drops the `undefined` filter and `{{method}}` matches ' +
        'every row. Give it its value where it is declared, or return early when it is missing.',
    },
  },
  create: (context) => ({
    CallExpression: (node) => check(context, node),
  }),
};
