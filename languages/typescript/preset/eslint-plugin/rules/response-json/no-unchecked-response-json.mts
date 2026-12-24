import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { unwrapAwait } from '../typed/node-views.mts';
import { calleeNameOf } from '../typed/syntax-views.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';

const { DefinitionType } = TSESLint.Scope;

type SourceCode = Readonly<TSESLint.SourceCode>;

type MessageId = 'uncheckedJson';

const BODY_READERS = new Set(['json', 'text', 'blob', 'arrayBuffer', 'formData', 'clone', 'body']);
const FETCH_OWNERS = new Set(['globalThis', 'window', 'self']);
const SEARCH_BOUNDARIES = new Set<string>([
  AST_NODE_TYPES.Program,
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);

function isFetchCall(node: TSESTree.Node | undefined): boolean {
  if (node?.type !== AST_NODE_TYPES.CallExpression || calleeNameOf(node.callee) !== 'fetch') {
    return false;
  }
  const { callee } = node;
  return (
    callee.type === AST_NODE_TYPES.Identifier ||
    (callee.type === AST_NODE_TYPES.MemberExpression &&
      callee.object.type === AST_NODE_TYPES.Identifier &&
      FETCH_OWNERS.has(callee.object.name))
  );
}

function isThenOfFetch(call: TSESTree.Node | undefined, callback: TSESTree.Node): boolean {
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.arguments[0] === callback &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    call.callee.property.type === AST_NODE_TYPES.Identifier &&
    call.callee.property.name === 'then' &&
    isFetchCall(call.callee.object)
  );
}

function isThenCallbackOfFetch(param: TSESTree.Identifier): boolean {
  const callback = param.parent;
  return (
    (callback.type === AST_NODE_TYPES.ArrowFunctionExpression ||
      callback.type === AST_NODE_TYPES.FunctionExpression) &&
    callback.params[0] === param &&
    isThenOfFetch(callback.parent, callback)
  );
}

function isResponseOrigin(definition: TSESLint.Scope.Definition): boolean {
  const { node, name } = definition;
  if (
    definition.type === DefinitionType.Variable &&
    node.type === AST_NODE_TYPES.VariableDeclarator
  ) {
    return node.id === name && node.init !== null && isFetchCall(unwrapAwait(node.init));
  }
  return (
    definition.type === DefinitionType.Parameter &&
    name.type === AST_NODE_TYPES.Identifier &&
    isThenCallbackOfFetch(name)
  );
}

function isGuardedBy(parent: TSESTree.Node, child: TSESTree.Node): boolean {
  return (
    parent.type === AST_NODE_TYPES.TryStatement && parent.block === child && parent.handler !== null
  );
}

function searched(node: TSESTree.Node): TSESTree.Node | undefined {
  const { parent } = node;
  return parent !== undefined && !SEARCH_BOUNDARIES.has(parent.type) ? parent : undefined;
}

function isInTryWithCatch(node: TSESTree.Node): boolean {
  return chainOf(node, searched).some((current) => {
    const parent = searched(current);
    return parent !== undefined && isGuardedBy(parent, current);
  });
}

function isCaught(call: TSESTree.CallExpression): boolean {
  const outer = call.parent;
  return (
    outer.type === AST_NODE_TYPES.MemberExpression &&
    outer.object === call &&
    outer.property.type === AST_NODE_TYPES.Identifier &&
    outer.property.name === 'catch'
  );
}

function readerName(member: TSESTree.MemberExpression): string | undefined {
  return member.property.type === AST_NODE_TYPES.Identifier && !member.computed
    ? member.property.name
    : undefined;
}

function isPlainBodyUse(reference: TSESLint.Scope.Reference): boolean {
  const { parent } = reference.identifier;
  return (
    parent.type === AST_NODE_TYPES.MemberExpression &&
    parent.object === reference.identifier &&
    BODY_READERS.has(String(readerName(parent)))
  );
}

function isJsonRead(
  node: TSESTree.CallExpression,
): TSESTree.Identifier | TSESTree.AwaitExpression | undefined {
  const { callee } = node;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    readerName(callee) !== 'json' ||
    node.arguments.length > 0
  ) {
    return undefined;
  }
  const { object } = callee;
  if (object.type === AST_NODE_TYPES.Identifier) {
    return object;
  }
  return object.type === AST_NODE_TYPES.AwaitExpression && isFetchCall(object.argument)
    ? object
    : undefined;
}

function isCheckedBefore(variable: TSESLint.Scope.Variable, target: TSESTree.Identifier): boolean {
  return variable.references.some(
    (reference) =>
      reference.isRead() &&
      reference.identifier !== target &&
      reference.identifier.range[0] < target.range[0] &&
      !isPlainBodyUse(reference),
  );
}

function isUncheckedResponse(
  sourceCode: SourceCode,
  node: TSESTree.CallExpression,
  target: TSESTree.Identifier,
): boolean {
  const variable = sourceCode
    .getScope(node)
    .references.find(({ identifier }) => identifier === target)?.resolved;
  return variable?.defs.some(isResponseOrigin) === true && !isCheckedBefore(variable, target);
}

function uncheckedName(sourceCode: SourceCode, node: TSESTree.CallExpression): string | undefined {
  const target = isJsonRead(node);
  if (target === undefined || isCaught(node) || isInTryWithCatch(node)) {
    return undefined;
  }
  if (target.type === AST_NODE_TYPES.AwaitExpression) {
    return 'response';
  }
  return isUncheckedResponse(sourceCode, node, target) ? target.name : undefined;
}

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'problem',
    docs: { description: 'Check the status of a fetch response before reading its body as JSON' },
    schema: [],
    messages: {
      uncheckedJson:
        '`{{name}}.json()` runs before `{{name}}.ok` or the status is checked, so an HTML ' +
        'error page from a proxy fails as an opaque `SyntaxError` and the status is lost; ' +
        'check `{{name}}.ok` first, or read `{{name}}.text()` and parse it inside `try`.',
    },
  },
  create(context) {
    const { sourceCode } = context;
    return {
      CallExpression(node) {
        const name = uncheckedName(sourceCode, node);
        if (name !== undefined) {
          context.report({ node, messageId: 'uncheckedJson', data: { name } });
        }
      },
    };
  },
};
