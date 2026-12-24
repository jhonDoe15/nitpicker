import type TypeScript from 'typescript';
import { ts } from '../syntax/typed.mts';
import { isFunctionValue } from '../syntax/function-values.mts';

function isDecorated(node: TypeScript.Node): boolean {
  return (
    (ts.canHaveDecorators(node) && (ts.getDecorators(node)?.length ?? 0) > 0) ||
    (ts.forEachChild(node, (child) => (isDecorated(child) ? true : undefined)) ?? false)
  );
}

function assigns(statement: TypeScript.Statement): boolean {
  if (!ts.isExpressionStatement(statement)) {
    return false;
  }
  const { expression } = statement;
  if (ts.isCallExpression(expression)) {
    return (
      expression.expression.kind === ts.SyntaxKind.SuperKeyword && expression.arguments.length === 0
    );
  }
  return (
    ts.isBinaryExpression(expression) &&
    expression.operatorToken.kind === ts.SyntaxKind.EqualsToken &&
    ts.isIdentifier(expression.right)
  );
}

function isBuilt(value: TypeScript.Expression | undefined): boolean {
  return value !== undefined && (ts.isNewExpression(value) || ts.isCallExpression(value));
}

function memberAdds(member: TypeScript.ClassElement): boolean {
  if (ts.isPropertyDeclaration(member)) {
    return isBuilt(member.initializer);
  }
  if (ts.isConstructorDeclaration(member)) {
    return !(member.body?.statements.every(assigns) ?? true);
  }
  return ts.isClassStaticBlockDeclaration(member);
}

export function classAdds(node: TypeScript.ClassDeclaration): boolean {
  return (
    (node.heritageClauses?.length ?? 0) > 0 || isDecorated(node) || node.members.some(memberAdds)
  );
}

function isPlain(statement: TypeScript.Statement): boolean {
  if (ts.isExportDeclaration(statement)) {
    return statement.moduleSpecifier === undefined;
  }
  if (ts.isVariableStatement(statement)) {
    return statement.declarationList.declarations.every(({ initializer }) =>
      isFunctionValue(initializer),
    );
  }
  return (
    ts.isImportDeclaration(statement) ||
    ts.isFunctionDeclaration(statement) ||
    ts.isInterfaceDeclaration(statement) ||
    ts.isTypeAliasDeclaration(statement)
  );
}

export function moduleAdds(source: TypeScript.SourceFile): boolean {
  return !source.statements.every(isPlain);
}
