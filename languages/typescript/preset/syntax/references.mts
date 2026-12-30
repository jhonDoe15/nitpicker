import type TypeScript from 'typescript';
import { ts } from './typed/typescript-compiler.mts';
import { cachedValue } from '../../../../shared/values/caching/cached-value.mts';
import { byText } from '../../../../shared/text-order/by-text.mts';
import { lazy } from '../../../../shared/rules/finding-parts.mts';

type Matcher = (node: TypeScript.Node) => boolean;

const notReferencedBy = lazy((): Matcher[] => [
  ts.isImportSpecifier,
  ts.isExportSpecifier,
  ts.isImportClause,
  ts.isNamespaceImport,
  ts.isNamespaceExport,
  ts.isExportAssignment,
  ts.isLabeledStatement,
  ts.isBreakOrContinueStatement,
]);

function descendants(roots: readonly TypeScript.Node[]): TypeScript.Node[] {
  const nodes = [...roots];
  for (const node of nodes) {
    ts.forEachChild(node, (child) => {
      nodes.push(child);
    });
  }
  return nodes;
}

const FILE_NODES = new WeakMap<TypeScript.SourceFile, TypeScript.Node[]>();

export function fileNodes(sourceFile: TypeScript.SourceFile): TypeScript.Node[] {
  return cachedValue(FILE_NODES, sourceFile, () => descendants([sourceFile]));
}

function isReference(node: TypeScript.Identifier): boolean {
  const parent = node.parent;
  if (ts.isShorthandPropertyAssignment(parent)) {
    return true;
  }
  if ('name' in parent && parent.name === node) {
    return false;
  }
  if (ts.isBindingElement(parent) && parent.propertyName === node) {
    return false;
  }
  if (ts.isQualifiedName(parent)) {
    return parent.left === node;
  }
  return !notReferencedBy().some((matches) => matches(parent));
}

function readIdentifiers(
  nodes: readonly TypeScript.Node[],
  ignored: Iterable<TypeScript.Node>,
): TypeScript.Identifier[] {
  const skipped = new Set(ignored);
  return descendants(nodes)
    .filter(ts.isIdentifier)
    .filter((node) => isReference(node) && !skipped.has(node));
}

function memberOf(node: TypeScript.Identifier): string | undefined {
  const parent = node.parent;
  if (ts.isPropertyAccessExpression(parent) && parent.expression === node) {
    return parent.name.text;
  }
  if (
    ts.isElementAccessExpression(parent) &&
    parent.expression === node &&
    ts.isStringLiteralLike(parent.argumentExpression)
  ) {
    return parent.argumentExpression.text;
  }
  return ts.isQualifiedName(parent) && parent.left === node ? parent.right.text : undefined;
}

export function referenceMembers(
  nodes: readonly TypeScript.Node[],
  ignored: Iterable<TypeScript.Node> = [],
): Map<string, (string | undefined)[] | undefined> {
  const reads = Map.groupBy(readIdentifiers(nodes, ignored), ({ text }) => text);
  return new Map(
    [...reads].map(([name, identifiers]) => {
      const members = identifiers.map(memberOf);
      const names = members.filter((member) => member !== undefined);
      return [
        name,
        names.length < members.length ? undefined : [...new Set(names)].toSorted(byText),
      ];
    }),
  );
}
