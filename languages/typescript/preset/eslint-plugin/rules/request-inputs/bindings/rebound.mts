import type TypeScript from 'typescript';
import { ts } from '../../typed/typescript-views.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';

function binds(name: TypeScript.BindingName, text: string): boolean {
  const pending = [name];
  for (const each of pending) {
    if (!ts.isIdentifier(each)) {
      appendAll(
        pending,
        each.elements.flatMap((element) => (ts.isBindingElement(element) ? [element.name] : [])),
      );
    }
  }
  return pending.some((each) => ts.isIdentifier(each) && each.text === text);
}

function declares(list: TypeScript.Node | undefined, text: string): boolean {
  return (
    list !== undefined &&
    ts.isVariableDeclarationList(list) &&
    list.declarations.some((entry) => binds(entry.name, text))
  );
}

function blockDeclares(statements: readonly TypeScript.Statement[], text: string): boolean {
  return statements.some(
    (statement) => ts.isVariableStatement(statement) && declares(statement.declarationList, text),
  );
}

function isLoop(
  scope: TypeScript.Node,
): scope is TypeScript.ForStatement | TypeScript.ForInOrOfStatement {
  return ts.isForStatement(scope) || ts.isForInStatement(scope) || ts.isForOfStatement(scope);
}

function scopeBinds(scope: TypeScript.Node, text: string): boolean {
  if (ts.isFunctionLike(scope)) {
    return scope.parameters.some((parameter) => binds(parameter.name, text));
  }
  if (ts.isCatchClause(scope)) {
    const declared = scope.variableDeclaration;
    return declared !== undefined && binds(declared.name, text);
  }
  if (isLoop(scope)) {
    return declares(scope.initializer, text);
  }
  if (ts.isBlock(scope)) {
    return blockDeclares(scope.statements, text);
  }
  return (
    ts.isCaseBlock(scope) && scope.clauses.some((clause) => blockDeclares(clause.statements, text))
  );
}

export function isRebound(identifier: TypeScript.Identifier): boolean {
  const scopes: TypeScript.Node[] = [identifier.parent];
  for (const scope of scopes) {
    if (!ts.isSourceFile(scope)) {
      scopes.push(scope.parent);
    }
  }
  return scopes.some((scope) => !ts.isSourceFile(scope) && scopeBinds(scope, identifier.text));
}
