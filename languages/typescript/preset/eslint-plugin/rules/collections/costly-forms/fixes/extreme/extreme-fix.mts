import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { allOf } from '../../../../../fixes/edits/plans.mts';
import { hasCommentIn, replacing, type ReportFix } from '../../../../../fixes/support/ranges.mts';
import { arrayItemTypes } from '../../../../support/array-items.mts';
import { hasArrayType } from '../../../../support/checked-types.mts';
import { typeServices, type Context } from '../../../../security/security-values.mts';
import { calledMember, memberName } from '../../repeated-runs.mts';
import { canBeUndefined, isStringLike, printedType } from '../element-types.mts';
import { inlineComparator, referencedComparator, type Comparator } from './comparators.mts';
import { extremeForm, hasOptionalContinuation, type ExtremeForm } from './extreme-form.mts';

const FRESH_METHODS = new Set([
  'concat',
  'filter',
  'flat',
  'flatMap',
  'map',
  'slice',
  'split',
  'toReversed',
  'toSorted',
  'toSpliced',
  'with',
]);
const FRESH_STATICS = new Map([
  ['Object', new Set(['entries', 'keys', 'values'])],
  ['Array', new Set(['from', 'of'])],
]);
const SOURCES = new Set<string>([
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.CallExpression,
  AST_NODE_TYPES.Identifier,
  AST_NODE_TYPES.MemberExpression,
]);

function isBuiltInReceiver(context: Context, receiver: TSESTree.Node, name: string): boolean {
  if (name !== 'split') {
    return hasArrayType(context, receiver) === 'yes';
  }
  const type = typeServices(context)?.getTypeAtLocation(receiver);
  return type !== undefined && isStringLike(type);
}

function isFresh(context: Context, source: TSESTree.Node): boolean {
  if (source.type === AST_NODE_TYPES.ArrayExpression) {
    return true;
  }
  const callee = source.type === AST_NODE_TYPES.CallExpression ? source.callee : undefined;
  return callee?.type === AST_NODE_TYPES.MemberExpression && isFreshResult(context, callee);
}

function isFreshResult(context: Context, callee: TSESTree.MemberExpression): boolean {
  const name = memberName(callee);
  if (name === undefined) {
    return false;
  }
  if (FRESH_METHODS.has(name)) {
    return isBuiltInReceiver(context, callee.object, name);
  }
  const owner = callee.object.type === AST_NODE_TYPES.Identifier ? callee.object.name : undefined;
  return FRESH_STATICS.get(String(owner))?.has(name) === true;
}

function comparatorOf(
  context: Context,
  call: TSESTree.CallExpression,
  isText: boolean,
): Comparator | undefined {
  const [argument] = call.arguments;
  if (argument === undefined) {
    return isText ? { candidate: 'candidate', best: 'best', less: 'candidate < best' } : undefined;
  }
  return argument.type === AST_NODE_TYPES.Identifier
    ? referencedComparator(context.sourceCode, argument)
    : inlineComparator(context.sourceCode, argument);
}

function keepsUndefinedOut(context: Context, form: ExtremeForm): boolean {
  const target = form.destructured?.element ?? form.replaced;
  const type = typeServices(context)?.getTypeAtLocation(target);
  return (type !== undefined && canBeUndefined(type)) || hasOptionalContinuation(form.replaced);
}

function reduceText(
  source: { readonly sourceText: string; readonly typeText: string },
  { direction }: ExtremeForm,
  { candidate, best, less }: Comparator,
): string {
  const choice =
    direction === 'first'
      ? `${best} === undefined || ${less} ? ${candidate} : ${best}`
      : `${best} !== undefined && ${less} ? ${best} : ${candidate}`;
  const { sourceText, typeText } = source;
  return `${sourceText}.reduce<${typeText} | undefined>((${best}, ${candidate}) => (${choice}), undefined)`;
}

function planFor(form: ExtremeForm, text: string) {
  const { destructured, replaced } = form;
  const rewrite = replacing(replaced.range, text);
  return destructured === undefined
    ? [rewrite]
    : [replacing(destructured.id.range, destructured.element.name), rewrite];
}

type Candidate = {
  readonly member: TSESTree.MemberExpression;
  readonly form: ExtremeForm;
};

function ordersOwnArray(context: Context, member: TSESTree.MemberExpression): boolean {
  const method = memberName(member);
  return (
    SOURCES.has(member.object.type) &&
    !member.optional &&
    (method === 'toSorted' || (method === 'sort' && isFresh(context, member.object))) &&
    hasArrayType(context, member.object, false) === 'yes'
  );
}

function rewritable(context: Context, call: TSESTree.CallExpression): Candidate | undefined {
  const member = calledMember(call);
  const form = extremeForm(call);
  return member !== undefined &&
    form !== undefined &&
    call.arguments.length <= 1 &&
    ordersOwnArray(context, member)
    ? { member, form }
    : undefined;
}

type Element = { readonly typeText: string; readonly comparator: Comparator };

function presentItem(context: Context, source: TSESTree.Node) {
  const items = arrayItemTypes(context, source)?.items;
  const item = items?.[0];
  return items?.length === 1 && item !== undefined && !canBeUndefined(item) ? item : undefined;
}

function elementOf(
  context: Context,
  call: TSESTree.CallExpression,
  source: TSESTree.Node,
): Element | undefined {
  const item = presentItem(context, source);
  if (item === undefined) {
    return undefined;
  }
  const typeText = printedType(context, call, item);
  const comparator = comparatorOf(context, call, isStringLike(item));
  return typeText !== undefined && !typeText.includes('=>') && comparator !== undefined
    ? { typeText, comparator }
    : undefined;
}

export function extremeFix(context: Context, call: TSESTree.CallExpression): ReportFix | undefined {
  const { sourceCode } = context;
  const candidate = rewritable(context, call);
  const element = candidate && elementOf(context, call, candidate.member.object);
  if (candidate === undefined || element === undefined) {
    return undefined;
  }
  const { member, form } = candidate;
  const range = form.destructured?.range ?? form.replaced.range;
  if (!keepsUndefinedOut(context, form) || hasCommentIn(sourceCode, range)) {
    return undefined;
  }
  const source = { sourceText: sourceCode.getText(member.object), typeText: element.typeText };
  return allOf(planFor(form, reduceText(source, form, element.comparator)));
}
