import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { depthFirst, isNode, objectChildren } from '../../rules/typed/node-views.mts';

type SourceCode = Readonly<TSESLint.SourceCode>;

function statementsOf(container: TSESTree.Node | undefined): readonly TSESTree.Node[] {
  if (
    container?.type === AST_NODE_TYPES.BlockStatement ||
    container?.type === AST_NODE_TYPES.Program
  ) {
    return container.body;
  }
  return container?.type === AST_NODE_TYPES.SwitchCase ? container.consequent : [];
}

function laterStatements(statement: TSESTree.Node): readonly TSESTree.Node[] {
  const body = statementsOf(statement.parent);
  const index = body.findIndex((item) => item === statement);
  return index === -1 ? [] : body.slice(index + 1);
}

function readsValue(sourceCode: SourceCode, node: TSESTree.Node, text: string): boolean {
  function same(part: TSESTree.Node): boolean {
    return sourceCode.getText(part) === text;
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return same(node.object);
  }
  return (
    node.type === AST_NODE_TYPES.CallExpression && (same(node.callee) || node.arguments.some(same))
  );
}

export function isNarrowingGuard(sourceCode: SourceCode, call: TSESTree.CallExpression): boolean {
  const [argument] = call.arguments;
  if (
    argument === undefined ||
    (argument.type !== AST_NODE_TYPES.Identifier &&
      argument.type !== AST_NODE_TYPES.MemberExpression) ||
    call.parent.type !== AST_NODE_TYPES.ExpressionStatement
  ) {
    return false;
  }
  const text = sourceCode.getText(argument);
  return laterStatements(call.parent).some((statement) => {
    for (const current of depthFirst<object>(statement, objectChildren)) {
      if (isNode(current) && readsValue(sourceCode, current, text)) {
        return true;
      }
    }
    return false;
  });
}
