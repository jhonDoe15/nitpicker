import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveConstant } from '../../analysis/constant-resolution.mts';
import { memberName } from '../../security/security-values.mts';
import { nameOf, type FileContext } from '../../typed/node-views.mts';
import { descendants, skipped } from '../io-origin.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { everyStep, type Step } from '../../analysis/steps/every-step.mts';

type MaybeNode = TSESTree.Node | undefined;
type FixedStep = Step<MaybeNode>;
export type StepBeyond = (target: TSESTree.Node) => FixedStep;

const { DefinitionType } = TSESLint.Scope;

export const CHUNKERS: ReadonlySet<string> = new Set([
  'chunk',
  'chunked',
  'chunks',
  'splitEvery',
  'cluster',
  'batch',
  'batches',
  'inGroupsOf',
]);
const KEEPS_SIZE = new Set([
  'filter',
  'map',
  'sort',
  'toSorted',
  'reverse',
  'toReversed',
  'flat',
  'fill',
  'keys',
]);
const OBJECT_VIEWS = new Set(['keys', 'values', 'entries']);
const SIZES = new Set(['length', 'size']);
const SETTINGS = new Set<string | undefined>([
  'config',
  'options',
  'opts',
  'params',
  'settings',
]);
const ARRAY = 'Array';
const MAX_DEPTH = 6;

function numericParts(target: TSESTree.Node): readonly TSESTree.Node[] | undefined {
  if (target.type === AST_NODE_TYPES.Literal) {
    return typeof target.value === 'number' ? [] : undefined;
  }
  if (target.type === AST_NODE_TYPES.UnaryExpression) {
    return [target.argument];
  }
  return target.type === AST_NODE_TYPES.BinaryExpression ? [target.left, target.right] : undefined;
}

export function numeric(context: FileContext, node: TSESTree.Node): boolean {
  const pending: { node: MaybeNode; depth: number }[] = [{ node, depth: 0 }];
  for (const entry of pending) {
    const target = resolveConstant(context, skipped(entry.node));
    const parts =
      target === undefined || entry.depth > MAX_DEPTH ? undefined : numericParts(target);
    if (parts === undefined) {
      return false;
    }
    appendAll(
      pending,
      parts.map((part) => ({ node: part, depth: entry.depth + 1 })),
    );
  }
  return true;
}

function isSetting({ object }: TSESTree.MemberExpression): boolean {
  const owner =
    object.type === AST_NODE_TYPES.MemberExpression ? memberName(object) : nameOf(object);
  return SETTINGS.has(owner);
}

function readsSize(node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const name = memberName(node) ?? '';
  return SIZES.has(name) && !(name === 'size' && isSetting(node));
}

export function explicitSize(node: TSESTree.Node): boolean {
  return ![...descendants(node)].some(readsSize);
}

export function resolvedValue(context: FileContext, node: MaybeNode): MaybeNode {
  const seen = [skipped(node)];
  for (const current of seen) {
    const next = skipped(resolveConstant(context, current));
    if (next === current || next === undefined || seen.length >= MAX_DEPTH) {
      return next;
    }
    seen.push(next);
  }
  return undefined;
}

function isEnum(context: FileContext, identifier: TSESTree.Identifier): boolean {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  return definition?.type === DefinitionType.TSEnumName;
}

function sizedWindow(context: FileContext, call: TSESTree.CallExpression): boolean {
  const [first, second] = call.arguments;
  if (
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(call.callee) === 'slice' &&
    second === undefined
  ) {
    return first !== undefined && numeric(context, first);
  }
  return second !== undefined && explicitSize(second);
}

function isLengthProperty(property: TSESTree.Node): property is TSESTree.Property {
  return property.type === AST_NODE_TYPES.Property && nameOf(property.key) === 'length';
}

function sizedByLength(context: FileContext, object: TSESTree.ObjectExpression): boolean {
  const length = object.properties.find(isLengthProperty);
  const value = length === undefined ? undefined : resolvedValue(context, length.value);
  return value !== undefined && explicitSize(value);
}

function copiedStep(context: FileContext, source: MaybeNode): FixedStep {
  const object = resolvedValue(context, source);
  return object?.type === AST_NODE_TYPES.ObjectExpression
    ? sizedByLength(context, object)
    : [source];
}

export function countOf(context: FileContext, node: MaybeNode): boolean {
  const value = resolvedValue(context, node);
  return value !== undefined && explicitSize(value);
}

export function calledName(call: TSESTree.CallExpression): string | undefined {
  const { callee } = call;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression ? memberName(callee) : undefined;
}

function isChunkCall(context: FileContext, node: TSESTree.Node): boolean {
  const target = resolveConstant(context, skipped(node));
  if (target.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const [, size] = target.arguments;
  return CHUNKERS.has(calledName(target) ?? '') && size !== undefined && explicitSize(size);
}

function isChunkVariable(context: FileContext, identifier: TSESTree.Identifier): boolean {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  const loop =
    definition?.type === DefinitionType.Variable ? definition.node.parent.parent : undefined;
  return loop?.type === AST_NODE_TYPES.ForOfStatement && isChunkCall(context, loop.right);
}

function builtStep(
  context: FileContext,
  call: TSESTree.CallExpression,
  { name, owner }: { readonly name: string; readonly owner: string | undefined },
): FixedStep | undefined {
  if (owner === 'Object' && OBJECT_VIEWS.has(name)) {
    return [call.arguments[0]];
  }
  if (owner === ARRAY && name === 'from') {
    return copiedStep(context, call.arguments[0]);
  }
  return name === ARRAY && call.arguments.length === 1
    ? countOf(context, call.arguments[0])
    : undefined;
}

function fixedCall(context: FileContext, call: TSESTree.CallExpression): FixedStep {
  const { callee } = call;
  const member = callee.type === AST_NODE_TYPES.MemberExpression ? callee : undefined;
  const name = calledName(call) ?? '';
  const owner = skipped(member?.object);
  if (['slice', 'splice'].includes(name)) {
    return sizedWindow(context, call);
  }
  const built = builtStep(context, call, { name, owner: nameOf(owner) });
  if (built !== undefined) {
    return built;
  }
  return KEEPS_SIZE.has(name) && owner !== undefined ? [owner] : false;
}

function arrayStep(target: TSESTree.ArrayExpression): FixedStep {
  if (target.elements.length === 0 || target.elements.some((element) => element === null)) {
    return false;
  }
  const spreads = target.elements
    .filter(
      (element): element is TSESTree.SpreadElement =>
        element?.type === AST_NODE_TYPES.SpreadElement,
    )
    .map((element) => element.argument);
  return spreads.length === 0 || spreads;
}

function isClosedObject(target: TSESTree.ObjectExpression): boolean {
  return (
    target.properties.length > 0 &&
    target.properties.every((property) => property.type === AST_NODE_TYPES.Property)
  );
}

function isSizedArray(context: FileContext, target: TSESTree.NewExpression): boolean {
  return (
    nameOf(target.callee) === ARRAY &&
    target.arguments.length === 1 &&
    countOf(context, target.arguments[0])
  );
}

function fixedStep(context: FileContext, target: TSESTree.Node): FixedStep {
  if (target.type === AST_NODE_TYPES.ArrayExpression) {
    return arrayStep(target);
  }
  if (target.type === AST_NODE_TYPES.ObjectExpression) {
    return isClosedObject(target);
  }
  if (target.type === AST_NODE_TYPES.CallExpression) {
    return fixedCall(context, target);
  }
  if (target.type === AST_NODE_TYPES.NewExpression) {
    return isSizedArray(context, target);
  }
  return (
    target.type === AST_NODE_TYPES.Identifier &&
    (isEnum(context, target) || isChunkVariable(context, target))
  );
}

export function isFixedCollection(
  context: FileContext,
  node: TSESTree.Node,
  stepBeyond: StepBeyond = () => false,
): boolean {
  return everyStep<MaybeNode>(node, MAX_DEPTH, (current) => {
    const target = resolvedValue(context, current);
    if (target === undefined) {
      return false;
    }
    const step = stepBeyond(target);
    return step === false ? fixedStep(context, target) : step;
  });
}
