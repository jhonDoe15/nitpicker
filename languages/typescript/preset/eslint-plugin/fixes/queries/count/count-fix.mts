import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName, unwrapped, type Context } from '../../../rules/security/security-values.mts';
import { placed } from '../../edits/placement.mts';
import { rewritten, type TextEdit } from '../../edits/text.mts';
import { hasCommentIn, replacing, type FixPlan } from '../../support/ranges.mts';
import { allOf } from '../../edits/plans.mts';
import { prismaCountEdits } from './prisma-count.mts';
import { typeormCountEdits } from './typeorm-count.mts';

export type CountSuggestion = {
  readonly messageId: 'useCount';
  readonly data: Readonly<Record<string, string>>;
  readonly plan: NonNullable<ReturnType<typeof allOf>>;
};

type Site = {
  readonly awaited: TSESTree.AwaitExpression;
  readonly member: TSESTree.Node;
  readonly site: TSESTree.Node;
};

function isBound(site: Site, member: TSESTree.MemberExpression): boolean {
  const declarator = site.awaited.parent;
  return (
    declarator.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.id.type === AST_NODE_TYPES.Identifier &&
    declarator.id.typeAnnotation === undefined &&
    declarator.init === site.awaited &&
    member.object === site.site
  );
}

function editsFor(context: Context, call: TSESTree.CallExpression): TextEdit[] | undefined {
  return prismaCountEdits(context, call) ?? typeormCountEdits(context, call);
}

type CountEdits = {
  readonly member: TSESTree.MemberExpression;
  readonly edits: readonly TextEdit[];
};

function countPlans(
  context: Context,
  site: Site,
  { member, edits }: CountEdits,
): FixPlan[] | undefined {
  if (isBound(site, member)) {
    const plans = edits.map(({ range, text }) => replacing(range, text));
    return [...plans, replacing(member.range, context.sourceCode.getText(member.object))];
  }
  if (member.object !== site.awaited) {
    return undefined;
  }
  return [rewritten(context.sourceCode.text, site.awaited.range, edits)]
    .filter((text) => text !== undefined)
    .map((text) => replacing(member.range, placed(member, text)));
}

function isLengthRead(node: TSESTree.Node): node is TSESTree.MemberExpression {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    !node.optional &&
    memberName(node) === 'length'
  );
}

function suggestionFor(
  context: Context,
  site: Site,
  { member, call }: { member: TSESTree.MemberExpression; call: TSESTree.CallExpression },
): CountSuggestion | undefined {
  const edits = editsFor(context, call);
  const plans = edits === undefined ? undefined : countPlans(context, site, { member, edits });
  const plan = plans === undefined ? undefined : allOf(plans);
  const method = edits?.[0]?.text;
  return plan === undefined || method === undefined
    ? undefined
    : { messageId: 'useCount', data: { method }, plan };
}

export function countFix(context: Context, site: Site): CountSuggestion | undefined {
  const { member, awaited } = site;
  const call = awaited.argument;
  if (
    !isLengthRead(member) ||
    call.type !== AST_NODE_TYPES.CallExpression ||
    unwrapped(call) !== call ||
    hasCommentIn(context.sourceCode, member.range)
  ) {
    return undefined;
  }
  return suggestionFor(context, site, { member, call });
}
