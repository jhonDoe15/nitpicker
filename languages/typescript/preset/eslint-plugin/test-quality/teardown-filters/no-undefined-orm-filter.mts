import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { contains } from '../../rules/analysis/ancestry/ancestry.mts';
import { bulkWrite } from './bulk-writes.mts';
import { inSetup, setByOuterSetup, teardownOf } from './callbacks.mts';
import { type Context, filteredNames } from './filtered-names.mts';
import { guarded } from './guards.mts';

const { DefinitionType } = TSESLint.Scope;

function startsUnset({ init }: TSESTree.VariableDeclarator): boolean {
  return init === null || (init.type === AST_NODE_TYPES.Identifier && init.name === 'undefined');
}

function declaredUnset(
  { defs }: TSESLint.Scope.Variable,
  teardown: TSESTree.Node,
): TSESTree.BindingName | undefined {
  const [definition, ...more] = defs;
  return more.length === 0 &&
    definition?.type === DefinitionType.Variable &&
    definition.parent.kind !== 'const' &&
    startsUnset(definition.node) &&
    definition.node.id === definition.name &&
    !contains(teardown, definition.node)
    ? definition.node.id
    : undefined;
}

function unsetUntilLater(variable: TSESLint.Scope.Variable, teardown: TSESTree.Node): boolean {
  const declared = declaredUnset(variable, teardown);
  const writes = variable.references.filter(
    (reference) => reference.isWrite() && reference.identifier !== declared,
  );
  return (
    declared !== undefined &&
    writes.length > 0 &&
    writes.every((write) => !contains(teardown, write.identifier) && inSetup(write.identifier)) &&
    !writes.some((write) => setByOuterSetup(write.identifier, teardown))
  );
}

function check(context: Context, call: TSESTree.CallExpression): void {
  const write = bulkWrite(call);
  if (write === undefined) {
    return;
  }
  const teardown = teardownOf(call);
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
        'teardown still runs, the client drops the `undefined` condition and `{{method}}` matches ' +
        'rows it should leave. Give it its value where it is declared, or return early when it ' +
        'is missing.',
    },
  },
  create: (context) => ({
    CallExpression: (node) => {
      check(context, node);
    },
  }),
};
