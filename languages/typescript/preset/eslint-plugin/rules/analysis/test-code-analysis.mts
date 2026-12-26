import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { PluginLayout } from '../typed/policy-views.mts';

export function memberName(node: TSESTree.Node): string | undefined {
  if (node.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const { property } = node;
  if (!node.computed) {
    return property.type === AST_NODE_TYPES.Identifier ? property.name : undefined;
  }
  return property.type === AST_NODE_TYPES.Literal && typeof property.value === 'string'
    ? property.value
    : undefined;
}

const browserTestModule = /^(?:@playwright\/|cypress(?:\/|$))/u;

export function isBrowserTestModule(source: string): boolean {
  return browserTestModule.test(source);
}

export function isBrowserEndToEndTest({
  sources,
  projectFile,
  layout,
}: {
  readonly sources: readonly string[];
  readonly projectFile: string;
  readonly layout: PluginLayout;
}): boolean {
  return sources.some(isBrowserTestModule) || layout.isEndToEndTest(projectFile);
}
