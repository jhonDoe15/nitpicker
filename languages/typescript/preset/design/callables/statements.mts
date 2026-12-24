import type TypeScript from 'typescript';
import { chainEnd, depthFirst, ts } from '../syntax/typed.mts';

type Statement = TypeScript.Statement;
type StatementList = TypeScript.Block | TypeScript.CaseOrDefaultClause;

function isWrapped({ parent }: TypeScript.Node): boolean {
  return (
    ts.isAwaitExpression(parent) ||
    ts.isVoidExpression(parent) ||
    ts.isParenthesizedExpression(parent) ||
    ts.isNonNullExpression(parent)
  );
}

function statementOf(node: TypeScript.Node): Statement | undefined {
  const value = chainEnd(node, (current) => (isWrapped(current) ? current.parent : undefined));
  return ts.isExpressionStatement(value.parent) ? value.parent : undefined;
}

function listOf({ parent }: Statement): StatementList | undefined {
  return ts.isBlock(parent) || ts.isCaseOrDefaultClause(parent) ? parent : undefined;
}

function outerList({ parent }: StatementList): StatementList | undefined {
  return ts.isTryStatement(parent) ? listOf(parent) : undefined;
}

function innerStatements(statement: Statement): Statement[] {
  return ts.isTryStatement(statement)
    ? [...statement.tryBlock.statements, ...(statement.finallyBlock?.statements ?? [])]
    : [];
}

function stepsOf(list: StatementList): Statement[] {
  return list.statements
    .flatMap((first) => [...depthFirst(first, innerStatements)])
    .filter((statement) => !(ts.isTryStatement(statement) || ts.isEmptyStatement(statement)));
}

export function placeOf(node: TypeScript.Node): string | undefined {
  const statement = statementOf(node);
  const list = statement === undefined ? undefined : listOf(statement);
  if (statement === undefined || list === undefined) {
    return undefined;
  }
  const outer = chainEnd(list, outerList);
  return `${String(outer.pos)}:${String(stepsOf(outer).indexOf(statement))}`;
}
