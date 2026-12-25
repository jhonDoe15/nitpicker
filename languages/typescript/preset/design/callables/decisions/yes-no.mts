import type TypeScript from 'typescript';
import { ts } from '../../syntax/typed.mts';
import { unwrap } from '../../syntax/nodes.mts';

type Node = TypeScript.Node;
type Clause = TypeScript.CaseOrDefaultClause;

const NEVER_HERE = /never|unreachable|exhaustive/iu;

function statementsOf(clause: Clause): readonly TypeScript.Statement[] {
  const [first] = clause.statements;
  return first !== undefined && ts.isBlock(first) && clause.statements.length === 1
    ? first.statements
    : clause.statements;
}

function answersYesOrNo(answer: Node): boolean {
  return answer.kind === ts.SyntaxKind.TrueKeyword || answer.kind === ts.SyntaxKind.FalseKeyword;
}

function neverComesHere(answer: Node): boolean {
  return (
    ts.isCallExpression(answer) &&
    ts.isIdentifier(answer.expression) &&
    NEVER_HERE.test(answer.expression.text)
  );
}

function choosesBy(statement: TypeScript.Statement): boolean {
  if (ts.isExpressionStatement(statement)) {
    return !neverComesHere(unwrap(statement.expression));
  }
  if (ts.isReturnStatement(statement)) {
    const answer = statement.expression && unwrap(statement.expression);
    return answer === undefined || !(answersYesOrNo(answer) || neverComesHere(answer));
  }
  return !(ts.isThrowStatement(statement) || ts.isBreakStatement(statement));
}

function selects(clause: Clause): boolean {
  const [statement, ...rest] = statementsOf(clause);
  return statement !== undefined && (rest.length > 0 || choosesBy(statement));
}

export function selectsAmongCases(clauses: readonly Clause[]): boolean {
  return clauses.some(selects);
}
