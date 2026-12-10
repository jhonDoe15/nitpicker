import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';
import { caughtReferences, logLevel } from './catch-shapes.mts';

const FAILURE_LEVELS = new Set(['warn', 'error', 'fatal']);

function loggedCall(statement: TSESTree.Statement): TSESTree.CallExpression | undefined {
  if (statement.type !== AST_NODE_TYPES.ExpressionStatement) {
    return undefined;
  }
  const expression = unwrapOf(statement.expression, TYPE_WRAPPERS);
  const call =
    expression.type === AST_NODE_TYPES.AwaitExpression
      ? unwrapOf(expression.argument, TYPE_WRAPPERS)
      : expression;
  const level = call.type === AST_NODE_TYPES.CallExpression ? logLevel(call) : undefined;
  return call.type === AST_NODE_TYPES.CallExpression &&
    level !== undefined &&
    FAILURE_LEVELS.has(level)
    ? call
    : undefined;
}

function isCaught(node: TSESTree.Node, references: ReadonlySet<TSESTree.Node>): boolean {
  return references.has(unwrapOf(node, TYPE_WRAPPERS));
}

function carriesCause(
  property: TSESTree.ObjectLiteralElement,
  references: ReadonlySet<TSESTree.Node>,
) {
  return (
    property.type === AST_NODE_TYPES.Property &&
    !property.computed &&
    ((property.key.type === AST_NODE_TYPES.Identifier && property.key.name === 'cause') ||
      (property.key.type === AST_NODE_TYPES.Literal && property.key.value === 'cause')) &&
    isCaught(property.value, references)
  );
}

function wrapsCaught(
  argument: TSESTree.CallExpressionArgument,
  references: ReadonlySet<TSESTree.Node>,
): boolean {
  const value = unwrapOf(argument, TYPE_WRAPPERS);
  return (
    references.has(value) ||
    (value.type === AST_NODE_TYPES.ObjectExpression &&
      value.properties.some((property) => carriesCause(property, references)))
  );
}

function rethrows(statement: TSESTree.Statement, references: ReadonlySet<TSESTree.Node>): boolean {
  if (statement.type !== AST_NODE_TYPES.ThrowStatement) {
    return false;
  }
  const thrown = unwrapOf(statement.argument, TYPE_WRAPPERS);
  if (
    thrown.type === AST_NODE_TYPES.NewExpression ||
    thrown.type === AST_NODE_TYPES.CallExpression
  ) {
    return thrown.arguments.some((argument) => wrapsCaught(argument, references));
  }
  return references.has(thrown);
}

function mentionsCaught(
  call: TSESTree.CallExpression,
  references: readonly TSESTree.Node[],
): boolean {
  const [start, end] = call.range;
  return references.some(({ range }) => range[0] >= start && range[1] <= end);
}

export const rule: TSESLint.RuleModule<'logAndRethrow'> = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Do not log a caught failure at warn or error level and then throw it again',
    },
    schema: [],
    messages: {
      logAndRethrow:
        'This catch logs the failure and then throws it, so one failure is reported twice: here and again where it is finally handled, and the log shows an error even when a caller handles it on purpose. Log it once: throw with the cause and let the handler that deals with it log it, or log it here and handle it (a fallback or an error response) without throwing. A debug or trace log is fine.',
    },
  },
  create(context) {
    const sourceCode = context.sourceCode;
    return {
      CatchClause(node) {
        const references = caughtReferences(sourceCode, node);
        const identities = new Set(references);
        const statements = node.body.body;
        const logged = statements.findIndex((statement, index) => {
          const call = loggedCall(statement);
          return (
            call !== undefined &&
            mentionsCaught(call, references) &&
            statements.slice(index + 1).some((later) => rethrows(later, identities))
          );
        });
        const call =
          logged === -1 || statements[logged] === undefined
            ? undefined
            : loggedCall(statements[logged]);
        if (call !== undefined) {
          context.report({ node: call, messageId: 'logAndRethrow' });
        }
      },
    };
  },
};
