import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../analysis/constant-resolution.mts';
import { guardsUnhandled, importsServerFrom, isFactoryBinding } from './mock-servers.mts';

type Context = Readonly<TSESLint.RuleContext<'passthrough', []>>;

const { DefinitionType } = TSESLint.Scope;

const OPTION = 'onUnhandledRequest';
const PASSES = new Set(['warn', 'bypass']);
const OWN_REQUESTS = /['"]supertest['"]/u;

function keyOf(property: TSESTree.Property): string | undefined {
  if (property.key.type === AST_NODE_TYPES.Identifier) {
    return property.key.name;
  }
  return property.key.type === AST_NODE_TYPES.Literal ? String(property.key.value) : undefined;
}

function passes(options: TSESTree.CallExpressionArgument | undefined): boolean {
  if (options === undefined) {
    return true;
  }
  if (options.type !== AST_NODE_TYPES.ObjectExpression) {
    return false;
  }
  let chosen = true;
  for (const property of options.properties) {
    if (property.type !== AST_NODE_TYPES.Property || property.computed) {
      return false;
    }
    if (keyOf(property) === OPTION) {
      const { value } = property;
      chosen = value.type === AST_NODE_TYPES.Literal && PASSES.has(String(value.value));
    }
  }
  return chosen;
}

function callsFactory(context: Context, { init }: TSESTree.VariableDeclarator): boolean {
  return (
    init?.type === AST_NODE_TYPES.CallExpression &&
    init.callee.type === AST_NODE_TYPES.Identifier &&
    isFactoryBinding(findVariable(context, init.callee, init.callee.name)?.defs[0])
  );
}

function isServer(context: Context, identifier: TSESTree.Identifier): boolean {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  if (definition?.type === DefinitionType.Variable) {
    return callsFactory(context, definition.node);
  }
  return (
    definition?.type === DefinitionType.ImportBinding &&
    importsServerFrom(definition, context.filename)
  );
}

function listeningServer(node: TSESTree.CallExpression): TSESTree.Identifier | undefined {
  const { callee } = node;
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    callee.property.name === 'listen' &&
    callee.object.type === AST_NODE_TYPES.Identifier
    ? callee.object
    : undefined;
}

export const rule: TSESLint.RuleModule<'passthrough'> = {
  meta: {
    type: 'problem',
    docs: { description: 'Make a mock server fail on a request that no handler matches' },
    schema: [],
    messages: {
      passthrough:
        "This mock server sends a request that no handler matches to the real network, so a test can depend on a live service and pass or fail with it. Listen with `onUnhandledRequest: 'error'`.",
    },
  },
  create(context) {
    const { text } = context.sourceCode;
    if (guardsUnhandled(text) || OWN_REQUESTS.test(text)) {
      return {};
    }
    return {
      CallExpression(node) {
        const server = listeningServer(node);
        if (server && passes(node.arguments[0]) && isServer(context, server)) {
          context.report({ node, messageId: 'passthrough' });
        }
      },
    };
  },
};
