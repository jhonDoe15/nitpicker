import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { PluginLayout } from '../typed/policy-views.mts';
import { memberName as staticMemberName } from '../security/security-values.mts';

export function memberName(node: TSESTree.Node): string | undefined {
  return node.type === AST_NODE_TYPES.MemberExpression ? staticMemberName(node) : undefined;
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
