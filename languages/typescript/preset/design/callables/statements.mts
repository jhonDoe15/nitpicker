import type TypeScript from 'typescript';
import { chainEnd, ts } from '../syntax/typed.mts';

type Statement = TypeScript.Statement;
type Place = { readonly list: number; readonly at: number };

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

function stepsOf(statement: Statement): number {
  if (ts.isTryStatement(statement)) {
    return sizeOf(statement.tryBlock.statements) + sizeOf(statement.finallyBlock?.statements ?? []);
  }
  return ts.isEmptyStatement(statement) ? 0 : 1;
}

function sizeOf(statements: readonly Statement[]): number {
  return statements.reduce((size, statement) => size + stepsOf(statement), 0);
}

function placeIn(statement: Statement): Place | undefined {
  const list = statement.parent;
  if (!ts.isBlock(list) && !ts.isCaseOrDefaultClause(list)) {
    return undefined;
  }
  const at = sizeOf(list.statements.slice(0, list.statements.indexOf(statement)));
  const attempt = list.parent;
  if (!ts.isTryStatement(attempt)) {
    return { list: list.pos, at };
  }
  const outer = placeIn(attempt);
  const before = list === attempt.finallyBlock ? sizeOf(attempt.tryBlock.statements) : 0;
  return outer === undefined ? undefined : { list: outer.list, at: outer.at + before + at };
}

export function placeOf(node: TypeScript.Node): string | undefined {
  const statement = statementOf(node);
  const place = statement === undefined ? undefined : placeIn(statement);
  return place === undefined ? undefined : `${String(place.list)}:${String(place.at)}`;
}
