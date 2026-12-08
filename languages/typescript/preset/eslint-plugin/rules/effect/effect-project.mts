import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { librariesForFile as untypedLibrariesForFile } from '../../../libraries/file-libraries.mts';
import { readHeadPolicy, type LibraryChoices } from '../typed/policy-views.mts';

type FileContext = { readonly filename: string; readonly cwd: string };
type Docs = { readonly requiresTypeChecking: boolean };
type Visitors = TSESLint.RuleListener;

export type EffectRule<MessageId extends string> = TSESLint.RuleModule<MessageId, [], Docs>;
export type EffectContext<MessageId extends string> = Readonly<TSESLint.RuleContext<MessageId, []>>;

const librariesForFile: (
  context: FileContext,
  libraries: LibraryChoices | undefined,
) => LibraryChoices | undefined = untypedLibrariesForFile;

const EFFECT = 'effect';

export function projectLibraries(): LibraryChoices | undefined {
  return readHeadPolicy().libraries;
}

export function whenEffect(
  context: FileContext,
  libraries: LibraryChoices | undefined,
  visitors: () => Visitors,
): Visitors {
  const found = librariesForFile(context, libraries);
  return found?.validation.includes(EFFECT) === true ? visitors() : {};
}

export function staticCallee(
  call: TSESTree.CallExpression,
): { readonly owner: string; readonly method: string } | undefined {
  const { callee } = call;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    callee.object.type !== AST_NODE_TYPES.Identifier ||
    callee.property.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  return { owner: callee.object.name, method: callee.property.name };
}

export function isTagRead(node: TSESTree.Node): node is TSESTree.MemberExpression {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    node.property.type === AST_NODE_TYPES.Identifier &&
    node.property.name === '_tag'
  );
}

export const EFFECT_DOCS = { requiresTypeChecking: false } as const;
