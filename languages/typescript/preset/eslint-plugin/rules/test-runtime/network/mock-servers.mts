import { readFileSync } from 'node:fs';
import { AST_NODE_TYPES, TSESLint } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { ts } from '../../typed/typescript-views.mts';
import { resolvedFile } from '../../../test-assertions/copied-constants/copied-constants-views.mts';

const { DefinitionType } = TSESLint.Scope;

const PACKAGE = 'msw/node';
const FACTORY = 'setupServer';
const OWN_GUARD = /request:unhandled|\bhttp\.all\(\s*(?:['"]\*['"]|\/\.\*\/)/u;

export function guardsUnhandled(text: string): boolean {
  return OWN_GUARD.test(text);
}

export function isFactoryBinding(definition: TSESLint.Scope.Definition | undefined): boolean {
  if (definition?.type !== DefinitionType.ImportBinding) {
    return false;
  }
  const { node, parent } = definition;
  return (
    node.type === AST_NODE_TYPES.ImportSpecifier &&
    node.imported.type === AST_NODE_TYPES.Identifier &&
    node.imported.name === FACTORY &&
    parent.type === AST_NODE_TYPES.ImportDeclaration &&
    parent.source.value === PACKAGE
  );
}

function importedFactory(statement: TypeScript.Statement): string | undefined {
  if (!(ts.isImportDeclaration(statement) && ts.isStringLiteral(statement.moduleSpecifier))) {
    return undefined;
  }
  const named = statement.importClause?.namedBindings;
  const elements =
    statement.moduleSpecifier.text === PACKAGE && named !== undefined && ts.isNamedImports(named)
      ? named.elements
      : [];
  return elements.find((one) => (one.propertyName ?? one.name).text === FACTORY)?.name.text;
}

function factoryName(source: TypeScript.SourceFile): string | undefined {
  for (const statement of source.statements) {
    const factory = importedFactory(statement);
    if (factory !== undefined) {
      return factory;
    }
  }
  return undefined;
}

function creates(statement: TypeScript.VariableStatement, name: string, factory: string): boolean {
  return statement.declarationList.declarations.some(
    ({ name: id, initializer }) =>
      ts.isIdentifier(id) &&
      id.text === name &&
      initializer !== undefined &&
      ts.isCallExpression(initializer) &&
      ts.isIdentifier(initializer.expression) &&
      initializer.expression.text === factory,
  );
}

function lists(statement: TypeScript.Statement, name: string): boolean {
  return (
    ts.isExportDeclaration(statement) &&
    statement.moduleSpecifier === undefined &&
    statement.exportClause !== undefined &&
    ts.isNamedExports(statement.exportClause) &&
    statement.exportClause.elements.some(
      (one) => one.name.text === name && one.propertyName === undefined,
    )
  );
}

function isExported(
  source: TypeScript.SourceFile,
  statement: TypeScript.VariableStatement,
  name: string,
): boolean {
  const modifiers = ts.getModifiers(statement);
  return (
    modifiers?.some(({ kind }) => kind === ts.SyntaxKind.ExportKeyword) === true ||
    source.statements.some((other) => lists(other, name))
  );
}

function declares(file: string, name: string): boolean {
  const text = readFileSync(file, 'utf8');
  if (guardsUnhandled(text)) {
    return false;
  }
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, false);
  const factory = factoryName(source);
  return (
    factory !== undefined &&
    source.statements.some(
      (statement) =>
        ts.isVariableStatement(statement) &&
        creates(statement, name, factory) &&
        isExported(source, statement, name),
    )
  );
}

export function importsServerFrom(
  definition: Extract<TSESLint.Scope.Definition, { type: 'ImportBinding' }>,
  containing: string,
): boolean {
  const { node, parent } = definition;
  if (
    node.type !== AST_NODE_TYPES.ImportSpecifier ||
    node.imported.type !== AST_NODE_TYPES.Identifier ||
    parent.type !== AST_NODE_TYPES.ImportDeclaration
  ) {
    return false;
  }
  const file = resolvedFile(parent.source.value, containing);
  return file !== undefined && declares(file, node.imported.name);
}
