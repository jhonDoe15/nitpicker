import { readFileSync } from 'node:fs';
import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import type { Scope } from '@typescript-eslint/utils/ts-eslint';
import type TypeScript from 'typescript';
import { resolvedFile } from '../../../test-assertions/copied-constants/copied-constants-views.mts';
import { ts } from '../../typed/typescript-views.mts';

const PACKAGE = 'msw/node';
const FACTORY = 'setupServer';
const OWN_GUARD = /request:unhandled|\bhttp\.all\(\s*(?:['"]\*['"]|\/\.\*\/)/u;

export function guardsUnhandled(text: string): boolean {
  return OWN_GUARD.test(text);
}

export function isFactoryBinding(definition: Scope.Definition | undefined): boolean {
  if (definition?.type !== 'ImportBinding') {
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

function factoryName(source: TypeScript.SourceFile): string | undefined {
  for (const statement of source.statements) {
    if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier)) {
      continue;
    }
    const named = statement.importClause?.namedBindings;
    if (statement.moduleSpecifier.text === PACKAGE && named && ts.isNamedImports(named)) {
      const found = named.elements.find((one) => (one.propertyName ?? one.name).text === FACTORY);
      if (found) {
        return found.name.text;
      }
    }
  }
  return undefined;
}

function creates(statement: TypeScript.Statement, name: string, factory: string): boolean {
  return (
    ts.isVariableStatement(statement) &&
    statement.declarationList.declarations.some(
      ({ name: id, initializer }) =>
        ts.isIdentifier(id) &&
        id.text === name &&
        initializer !== undefined &&
        ts.isCallExpression(initializer) &&
        ts.isIdentifier(initializer.expression) &&
        initializer.expression.text === factory,
    )
  );
}

function isExported(
  source: TypeScript.SourceFile,
  statement: TypeScript.Statement,
  name: string,
): boolean {
  const modifiers = ts.canHaveModifiers(statement) ? ts.getModifiers(statement) : undefined;
  return (
    modifiers?.some(({ kind }) => kind === ts.SyntaxKind.ExportKeyword) === true ||
    source.statements.some(
      (other) =>
        ts.isExportDeclaration(other) &&
        other.moduleSpecifier === undefined &&
        other.exportClause !== undefined &&
        ts.isNamedExports(other.exportClause) &&
        other.exportClause.elements.some(
          (one) => one.name.text === name && one.propertyName === undefined,
        ),
    )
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
      (statement) => creates(statement, name, factory) && isExported(source, statement, name),
    )
  );
}

export function importsServerFrom(
  definition: Extract<Scope.Definition, { type: 'ImportBinding' }>,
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
