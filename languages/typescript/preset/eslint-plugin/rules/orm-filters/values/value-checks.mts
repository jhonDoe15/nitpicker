import type TypeScript from 'typescript';
import { chainEnd } from '../../../../../../../shared/traversal.mts';
import type { ProgramScope } from '../../program-rules/typed-program-rule.mts';
import { calleeName } from '../../request-inputs/sources/request-calls.mts';
import { descendantsOf, ts } from '../../typed/typescript-views.mts';

type Leaving = 'statement' | 'call';

export type Test = {
  readonly holder: TypeScript.Node;
  readonly condition: TypeScript.Expression;
  readonly leaving: Leaving | undefined;
};

export type Checks = {
  readonly calls: readonly TypeScript.CallExpression[];
  readonly tests: readonly Test[];
};

const CHECK = /^(?:assert|check|ensure|expect|invariant|require|validate|verify)(?:$|[A-Z_])/u;
const LEAVING_CALL = /^(?:exit|forbidden|notFound|permanentRedirect|redirect|unauthorized)$/u;
const LEAVING_STATEMENTS: ReadonlySet<TypeScript.SyntaxKind> = new Set([
  ts.SyntaxKind.ReturnStatement,
  ts.SyntaxKind.ThrowStatement,
  ts.SyntaxKind.BreakStatement,
  ts.SyntaxKind.ContinueStatement,
]);

function isLeavingCall({ expression }: TypeScript.ExpressionStatement, scope: ProgramScope) {
  const call = ts.isAwaitExpression(expression) ? expression.expression : expression;
  return (
    ts.isCallExpression(call) &&
    (LEAVING_CALL.test(calleeName(call) ?? '') ||
      (scope.checker.getTypeAtLocation(call).flags & ts.TypeFlags.Never) !== 0)
  );
}

function leavingOf(
  statement: TypeScript.Statement | undefined,
  scope: ProgramScope,
): Leaving | undefined {
  if (statement === undefined) {
    return undefined;
  }
  const last = chainEnd(statement, (node) =>
    ts.isBlock(node) ? node.statements.at(-1) : undefined,
  );
  if (ts.isExpressionStatement(last)) {
    return isLeavingCall(last, scope) ? 'call' : undefined;
  }
  return LEAVING_STATEMENTS.has(last.kind) ? 'statement' : undefined;
}

function testOf(node: TypeScript.Node, scope: ProgramScope): Test | undefined {
  if (ts.isIfStatement(node)) {
    const leaving = leavingOf(node.thenStatement, scope) ?? leavingOf(node.elseStatement, scope);
    return { holder: node, condition: node.expression, leaving };
  }
  if (ts.isConditionalExpression(node)) {
    return { holder: node, condition: node.condition, leaving: undefined };
  }
  return ts.isBinaryExpression(node) &&
    node.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken
    ? { holder: node, condition: node.left, leaving: undefined }
    : undefined;
}

export function checksIn(scope: ProgramScope): Checks {
  const nodes = descendantsOf(scope.sourceFile);
  return {
    calls: nodes
      .filter((node) => ts.isCallExpression(node))
      .filter((call) => CHECK.test(calleeName(call) ?? '')),
    tests: nodes.map((node) => testOf(node, scope)).filter((test) => test !== undefined),
  };
}
