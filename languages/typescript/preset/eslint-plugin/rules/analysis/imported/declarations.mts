import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { resolveModuleSpecifier as untypedResolve } from '../../../../modules/module-resolution.mts';
import { readTextFile } from '../../react/support/file-reads.mts';
import {
  readStamped,
  scriptKindOf,
  type StampedCache,
} from '../../react/support/typed-sources.mts';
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

function parse(file: string): TypeScript.SourceFile | undefined {
  const read = readTextFile(file);
  return read.kind === 'read'
    ? ts.createSourceFile(file, read.text, ts.ScriptTarget.Latest, true, scriptKindOf(file))
    : undefined;
}

export function functionNamed(
  source: TypeScript.SourceFile,
  name: string,
): TypeScript.FunctionLikeDeclaration | undefined {
  for (const statement of source.statements) {
    if (ts.isFunctionDeclaration(statement) && statement.name?.text === name && statement.body) {
      return statement;
    }
    const declarations = ts.isVariableStatement(statement)
      ? statement.declarationList.declarations
      : [];
    for (const { name: declared, initializer } of declarations) {
      if (
        ts.isIdentifier(declared) &&
        declared.text === name &&
        initializer !== undefined &&
        (ts.isArrowFunction(initializer) || ts.isFunctionExpression(initializer))
      ) {
        return initializer;
      }
    }
  }
  return undefined;
}

export function functionFrom(
  containingFile: string,
  specifier: string,
  name: string,
): ImportedFunction | undefined {
  const resolved = resolveModuleSpecifier(specifier, containingFile);
  if (resolved.kind !== 'file' || resolved.path === undefined) {
    return undefined;
  }
  const source = readStamped(sources, resolved.path, parse);
  const declaration = source === undefined ? undefined : functionNamed(source, name);
  return declaration === undefined ? undefined : { file: resolved.path, declaration };
}

export function importedFunction(
  context: SourceContext & { readonly filename: string },
  callee: TSESTree.Node,
): ImportedFunction | undefined {
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const definition = findVariable(context, callee, callee.name)?.defs[0];
  const specifier = definition?.node;
  const declaration = definition?.parent;
  if (
    specifier?.type !== AST_NODE_TYPES.ImportSpecifier ||
    declaration?.type !== AST_NODE_TYPES.ImportDeclaration ||
    specifier.imported.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  return functionFrom(context.filename, declaration.source.value, specifier.imported.name);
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
    if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier)) {
      continue;
    }
    const bindings = statement.importClause?.namedBindings;
    const element =
      bindings !== undefined && ts.isNamedImports(bindings)
        ? bindings.elements.find((candidate) => candidate.name.text === name)
        : undefined;
    if (element !== undefined) {
      const imported = (element.propertyName ?? element.name).text;
      return functionFrom(file, statement.moduleSpecifier.text, imported);
    }
  }
  return undefined;
}
