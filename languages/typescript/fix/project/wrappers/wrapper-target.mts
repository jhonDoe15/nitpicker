import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { exportsName } from '../edits/declines.mts';
import type { Project } from '../typed/project-types.mts';

export type WrapperDeclaration = {
  readonly statement: TypeScript.Statement;
  readonly fn: TypeScript.Node;
  readonly nameNode: TypeScript.Identifier;
};

export type TargetOrigin = {
  readonly module: string;
  readonly imported: string;
  readonly local: string;
};

const ts = typescriptApi();
function variableWrapper(
  statement: TypeScript.VariableStatement,
  name: string,
): WrapperDeclaration | undefined {
  const [only] = statement.declarationList.declarations;
  const named = only !== undefined && ts.isIdentifier(only.name) && only.name.text === name;
  return named && only.initializer !== undefined
    ? { statement, fn: only.initializer, nameNode: only.name }
    : undefined;
}

function declarationWrapper(
  statement: TypeScript.Statement,
  name: string,
): WrapperDeclaration | undefined {
  if (ts.isFunctionDeclaration(statement) && statement.name?.text === name) {
    return { statement, fn: statement, nameNode: statement.name };
  }
  return ts.isVariableStatement(statement) ? variableWrapper(statement, name) : undefined;
}

export function wrapperDeclaration(
  sourceFile: TypeScript.SourceFile | undefined,
  name: string,
): WrapperDeclaration | undefined {
  return sourceFile?.statements
    .map((statement) => declarationWrapper(statement, name))
    .find((found) => found !== undefined);
}

function bodyOf(fn: TypeScript.Node): TypeScript.Node | undefined {
  return ts.isFunctionDeclaration(fn) || ts.isArrowFunction(fn) || ts.isFunctionExpression(fn)
    ? fn.body
    : undefined;
}

function resultOf(body: TypeScript.Node | undefined): TypeScript.Node | undefined {
  if (body === undefined || !ts.isBlock(body)) {
    return body;
  }
  const [only] = body.statements;
  return only !== undefined && ts.isReturnStatement(only) ? only.expression : undefined;
}

function awaited(expression: TypeScript.Node | undefined): TypeScript.Node | undefined {
  return expression !== undefined && ts.isAwaitExpression(expression)
    ? expression.expression
    : expression;
}

function forwardedCallee(fn: TypeScript.Node): TypeScript.Identifier | undefined {
  const call = awaited(resultOf(bodyOf(fn)));
  return call !== undefined && ts.isCallExpression(call) && ts.isIdentifier(call.expression)
    ? call.expression
    : undefined;
}

function importedOrigin(
  project: Project,
  { name, specifier }: { readonly name: string; readonly specifier: TypeScript.ImportSpecifier },
): TargetOrigin | undefined {
  const { moduleSpecifier } = specifier.parent.parent.parent;
  const module = ts.isStringLiteral(moduleSpecifier)
    ? project.resolve(moduleSpecifier.text, name)
    : undefined;
  return module === undefined
    ? undefined
    : {
        module,
        imported: (specifier.propertyName ?? specifier.name).text,
        local: specifier.name.text,
      };
}

export function targetOrigin(
  project: Project,
  { name, fn }: { readonly name: string; readonly fn: TypeScript.Node },
): TargetOrigin | undefined {
  const callee = forwardedCallee(fn);
  if (callee === undefined) {
    return undefined;
  }
  const checker = project.program.getTypeChecker();
  const declaration = checker.getSymbolAtLocation(callee)?.declarations?.[0];
  if (declaration !== undefined && ts.isImportSpecifier(declaration)) {
    return importedOrigin(project, { name, specifier: declaration });
  }
  return declaration !== undefined && exportsName(project, name, callee.text)
    ? { module: name, imported: callee.text, local: callee.text }
    : undefined;
}
