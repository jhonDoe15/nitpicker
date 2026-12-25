import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../../../typed/node-views.mts';

type Pattern = { readonly pattern: TSESTree.Node; readonly path: readonly string[] };

export const DEFAULTED = '=';

export function keyOf(property: TSESTree.Property): string | undefined {
  return property.computed ? undefined : nameOf(property.key);
}

function propertyPattern(property: TSESTree.Property | TSESTree.RestElement): Pattern[] {
  const key = property.type === AST_NODE_TYPES.Property ? keyOf(property) : undefined;
  return property.type === AST_NODE_TYPES.Property && key !== undefined
    ? [{ pattern: property.value, path: [key] }]
    : [];
}

function innerPatterns(pattern: TSESTree.Node): Pattern[] {
  if (pattern.type === AST_NODE_TYPES.AssignmentPattern) {
    return [{ pattern: pattern.left, path: [DEFAULTED] }];
  }
  return pattern.type === AST_NODE_TYPES.ObjectPattern
    ? pattern.properties.flatMap(propertyPattern)
    : [];
}

export function pathTo(name: TSESTree.Node, whole: TSESTree.Node): readonly string[] | undefined {
  const patterns: Pattern[] = [{ pattern: whole, path: [] }];
  for (const { pattern, path } of patterns) {
    if (pattern === name) {
      return path;
    }
    for (const inner of innerPatterns(pattern)) {
      patterns.push({ pattern: inner.pattern, path: [...path, ...inner.path] });
    }
  }
  return undefined;
}
