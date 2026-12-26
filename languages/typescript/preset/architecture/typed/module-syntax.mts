import type TypeScript from 'typescript';
import { chainOf, typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { isNode } from './syntax-views.mts';

export const REQUIRE = 'require';

const ts = typescriptApi();

function hasRuntimeImport(node: TypeScript.ImportDeclaration): boolean {
  const clause = node.importClause;
  if (clause === undefined) {
    return true;
  }
  if (ts.isTypeOnlyImportDeclaration(clause)) {
    return false;
  }
  if (clause.name !== undefined || clause.namedBindings === undefined) {
    return true;
  }
  return (
    !ts.isNamedImports(clause.namedBindings) ||
    clause.namedBindings.elements.length === 0 ||
    clause.namedBindings.elements.some((binding) => !binding.isTypeOnly)
  );
}

function hasRuntimeExport(node: TypeScript.ExportDeclaration): boolean {
  if (node.isTypeOnly) {
    return false;
  }
  return (
    node.exportClause === undefined ||
    !ts.isNamedExports(node.exportClause) ||
    node.exportClause.elements.length === 0 ||
    node.exportClause.elements.some((binding) => !binding.isTypeOnly)
  );
}

export function staticCallName(expression: TypeScript.Expression): string | undefined {
  const parts: string[] = [];
  for (const node of chainOf<TypeScript.Node>(expression, (current) =>
    'expression' in current && isNode(current.expression) ? current.expression : undefined,
  )) {
    if (ts.isIdentifier(node)) {
      return [node.text, ...parts.toReversed()].join('.');
    }
    if (ts.isParenthesizedExpression(node)) {
      continue;
    }
    if (ts.isPropertyAccessExpression(node)) {
      parts.push(node.name.text);
      continue;
    }
    if (ts.isElementAccessExpression(node) && ts.isStringLiteralLike(node.argumentExpression)) {
      parts.push(node.argumentExpression.text);
      continue;
    }
    return undefined;
  }
  return undefined;
}

function requireAssignmentOf(
  node: TypeScript.Node,
): { readonly specifier: TypeScript.Node | undefined; readonly form: string } | undefined {
  if (
    ts.isImportEqualsDeclaration(node) &&
    !node.isTypeOnly &&
    ts.isExternalModuleReference(node.moduleReference)
  ) {
    return { specifier: node.moduleReference.expression, form: REQUIRE };
  }
  return undefined;
}

export function moduleDependencyOf(
  node: TypeScript.Node,
): { readonly specifier: TypeScript.Node | undefined; readonly form: string } | undefined {
  if (ts.isImportDeclaration(node) && hasRuntimeImport(node)) {
    return { specifier: node.moduleSpecifier, form: 'import' };
  }
  if (
    ts.isExportDeclaration(node) &&
    node.moduleSpecifier !== undefined &&
    hasRuntimeExport(node)
  ) {
    return { specifier: node.moduleSpecifier, form: 'export' };
  }
  return requireAssignmentOf(node);
}
