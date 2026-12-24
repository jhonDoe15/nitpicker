import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../rules/typed/node-views.mts';
import { containsNode } from '../support/nodes.mts';
import { hasCommentIn, replacing, type FixPlan } from '../support/ranges.mts';
import { isDeclared } from '../support/scope.mts';
import { largest, smallest } from '../../../../../../shared/lists/lists.mts';

type PausedWork = {
  readonly subject: string;
  readonly between: readonly TSESTree.Node[];
  readonly range: TSESTree.Range;
};

const DECLARATIONS = new Set<string>([
  AST_NODE_TYPES.VariableDeclaration,
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.ClassDeclaration,
]);
const ESCAPES = new Set<string>([
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.BreakStatement,
  AST_NODE_TYPES.ContinueStatement,
  AST_NODE_TYPES.YieldExpression,
]);

function unpausedSubject(sourceCode: SourceCode, statement: TSESTree.Node): string | undefined {
  if (
    statement.type !== AST_NODE_TYPES.ExpressionStatement ||
    statement.expression.type !== AST_NODE_TYPES.AwaitExpression
  ) {
    return undefined;
  }
  const call = statement.expression.argument;
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const { callee } = call;
  const isUnpause =
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.name === 'unpause' &&
    call.arguments.length === 0;
  return isUnpause ? sourceCode.getText(callee.object) : undefined;
}

function movesOut(sourceCode: SourceCode, statement: TSESTree.Node): boolean {
  return (
    DECLARATIONS.has(statement.type) ||
    containsNode(sourceCode, statement, {
      matches: (node) =>
        ESCAPES.has(node.type) ||
        (node.type === AST_NODE_TYPES.Identifier && node.name === 'arguments'),
      intoFunctions: false,
    })
  );
}

type Awaited = {
  readonly statement: TSESTree.ExpressionStatement;
  readonly body: readonly TSESTree.Node[];
};

function isStatementList(
  node: TSESTree.Node | undefined,
): node is TSESTree.BlockStatement | TSESTree.Program {
  return node?.type === AST_NODE_TYPES.BlockStatement || node?.type === AST_NODE_TYPES.Program;
}

function awaitedStatement(call: TSESTree.CallExpression): Awaited | undefined {
  const statement = call.parent.parent;
  const block = statement?.parent;
  return call.parent.type === AST_NODE_TYPES.AwaitExpression &&
    statement?.type === AST_NODE_TYPES.ExpressionStatement &&
    isStatementList(block)
    ? { statement, body: block.body }
    : undefined;
}

function isMovable(sourceCode: SourceCode, between: readonly TSESTree.Node[]): boolean {
  return between.length > 0 && !between.some((item) => movesOut(sourceCode, item));
}

function pausedWork(sourceCode: SourceCode, call: TSESTree.CallExpression): PausedWork | undefined {
  const site = awaitedStatement(call);
  if (site === undefined || call.callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const { statement, body } = site;
  const subject = sourceCode.getText(call.callee.object);
  const index = body.indexOf(statement);
  const last = body.findIndex(
    (candidate, position) => position > index && unpausedSubject(sourceCode, candidate) === subject,
  );
  const closing = body[last];
  const between = closing === undefined ? [] : body.slice(index + 1, last);
  return closing !== undefined && isMovable(sourceCode, between)
    ? { subject, between, range: [statement.range[0], closing.range[1]] }
    : undefined;
}

function workText(sourceCode: SourceCode, between: readonly TSESTree.Node[]): string {
  const start = smallest(between.map((item) => item.range[0]));
  const end = largest(between.map((item) => item.range[1]));
  const lineStart = sourceCode.text.lastIndexOf('\n', start - 1) + 1;
  const isIndented = /^[ \t]*$/u.test(sourceCode.text.slice(lineStart, start));
  return sourceCode.text.slice(isIndented ? lineStart : start, end);
}

export function pauseFix(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): FixPlan | undefined {
  const paused = pausedWork(sourceCode, call);
  if (paused === undefined || !isDeclared(sourceCode, call, 'withPausedContainer')) {
    return undefined;
  }
  if (hasCommentIn(sourceCode, paused.range)) {
    return undefined;
  }
  const work = workText(sourceCode, paused.between);
  return replacing(
    paused.range,
    `await withPausedContainer(${paused.subject}, async () => {\n${work}\n});`,
  );
}
