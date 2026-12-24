import type TypeScript from 'typescript';
import { chainEnd, ts } from '../syntax/typed.mts';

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

function stepsOf(list: StatementList): Statement[] {
  const steps: Statement[] = [];
  const pending = [...list.statements].toReversed();
  for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
    if (ts.isTryStatement(next)) {
      const inner = [...next.tryBlock.statements, ...(next.finallyBlock?.statements ?? [])];
      pending.push(...inner.toReversed());
    } else if (!ts.isEmptyStatement(next)) {
      steps.push(next);
    }
  }
  return steps;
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
