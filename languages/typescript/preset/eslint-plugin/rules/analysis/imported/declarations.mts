import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { resolveModuleSpecifier as untypedResolve } from '../../../../modules/module-resolution.mts';
import { parsedFile, readStamped, type StampedCache } from '../../react/support/typed-sources.mts';
import { ts } from '../../typed/typescript-views.mts';
import { findVariable, type SourceContext } from '../constant-resolution.mts';

type Resolution = { readonly kind: string; readonly path?: string };

const resolveModuleSpecifier: (written: string, containingFile: string) => Resolution =
  untypedResolve;
const sources: StampedCache<TypeScript.SourceFile | undefined> = new Map();

export type ImportedFunction = {
  readonly file: string;
  readonly declaration: TypeScript.FunctionLikeDeclaration;
};

function isFunctionValue(
  value: TypeScript.Expression | undefined,
): value is TypeScript.ArrowFunction | TypeScript.FunctionExpression {
  return value !== undefined && (ts.isArrowFunction(value) || ts.isFunctionExpression(value));
}

function functionDeclaredBy(
  statement: TypeScript.Statement,
  name: string,
): TypeScript.FunctionLikeDeclaration | undefined {
  if (ts.isFunctionDeclaration(statement)) {
    return statement.name?.text === name && statement.body ? statement : undefined;
  }
  const declarations = ts.isVariableStatement(statement)
    ? statement.declarationList.declarations
    : [];
  return declarations
    .filter((declaration) => ts.isIdentifier(declaration.name) && declaration.name.text === name)
    .map((declaration) => declaration.initializer)
    .find(isFunctionValue);
}

function functionNamed(
  source: TypeScript.SourceFile,
  name: string,
): TypeScript.FunctionLikeDeclaration | undefined {
  for (const statement of source.statements) {
    const found = functionDeclaredBy(statement, name);
    if (found !== undefined) {
      return found;
    }
  }
  return undefined;
}

function functionFrom(
  containingFile: string,
  specifier: string,
  name: string,
): ImportedFunction | undefined {
  const resolved = resolveModuleSpecifier(specifier, containingFile);
  if (resolved.kind !== 'file' || resolved.path === undefined) {
    return undefined;
  }
  const source = readStamped(sources, resolved.path, parsedFile);
  const declaration = source === undefined ? undefined : functionNamed(source, name);
  return declaration === undefined ? undefined : { file: resolved.path, declaration };
}

function importSpecifierOf(
  context: SourceContext,
  callee: TSESTree.Node,
): TSESTree.ImportSpecifier | undefined {
  const definition =
    callee.type === AST_NODE_TYPES.Identifier
      ? findVariable(context, callee, callee.name)?.defs[0]
      : undefined;
  return definition?.node.type === AST_NODE_TYPES.ImportSpecifier ? definition.node : undefined;
}

export function importedFunction(
  context: SourceContext & { readonly filename: string },
  callee: TSESTree.Node,
): ImportedFunction | undefined {
  const specifier = importSpecifierOf(context, callee);
  if (
    specifier?.imported.type !== AST_NODE_TYPES.Identifier ||
    specifier.parent.type !== AST_NODE_TYPES.ImportDeclaration
  ) {
    return undefined;
  }
  return functionFrom(context.filename, specifier.parent.source.value, specifier.imported.name);
}

type NamedImport = { readonly specifier: string; readonly imported: string };

function namedImport(statement: TypeScript.Statement, name: string): NamedImport | undefined {
  if (!(ts.isImportDeclaration(statement) && ts.isStringLiteral(statement.moduleSpecifier))) {
    return undefined;
  }
  const bindings = statement.importClause?.namedBindings;
  const elements = bindings !== undefined && ts.isNamedImports(bindings) ? bindings.elements : [];
  const element = elements.find((candidate) => candidate.name.text === name);
  return element === undefined
    ? undefined
    : {
        specifier: statement.moduleSpecifier.text,
        imported: (element.propertyName ?? element.name).text,
      };
}

export function functionInScope(
  source: TypeScript.SourceFile,
  file: string,
  name: string,
): ImportedFunction | undefined {
  const local = functionNamed(source, name);
  if (local !== undefined) {
    return { file, declaration: local };
  }
  for (const statement of source.statements) {
    const found = namedImport(statement, name);
    if (found !== undefined) {
      return functionFrom(file, found.specifier, found.imported);
    }
  }
  return undefined;
}
