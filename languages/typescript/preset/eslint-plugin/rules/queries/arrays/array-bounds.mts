import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, isFunctionNode } from '../../analysis/constant-resolution.mts';
import { isFixedList } from './sources/fixed-lists.mts';
import { descendants } from '../../concurrency/io-origin.mts';
import {
  callName,
  memberName,
  typeServices,
  unwrapped,
  type Context,
} from '../../security/security-values.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { isNode, nameOf, type FunctionNode } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { chainSteps } from '../query-chains.mts';
import { grownParts, type Parts } from './grown-lists.mts';
import { copiedSource, sameSizeSource } from './same-size.mts';
import {
  chunkedCallback,
  chunkedLoop,
  constInit,
  decorated,
  isLimitedLoader,
} from './sources/chunks.mts';

type MaybeNode = TSESTree.Node | undefined;
/** What shows that a value is a list: nothing for a spread one, its form for a query value, its type for rows. */
export type Evidence = 'spread' | 'value' | 'rows';

const FLAT_MAP = 'flatMap';
const ARRAY_MAKERS = new Set<string | undefined>([
  'map',
  'filter',
  FLAT_MAP,
  'flat',
  'concat',
  'split',
  'toSorted',
  'toReversed',
]);
const ARRAY_STATICS = new Set<string | undefined>(['from', 'keys', 'values', 'entries']);
const ARRAY_ANNOTATIONS = new Set<string | undefined>([AST_NODE_TYPES.TSArrayType]);
const EVIDENT_TYPES: readonly AST_NODE_TYPES[] = [
  AST_NODE_TYPES.Identifier,
  AST_NODE_TYPES.MemberExpression,
  AST_NODE_TYPES.CallExpression,
  AST_NODE_TYPES.ArrayExpression,
];
const ARRAY_TYPE_NAMES = new Set<string | undefined>(['Array', 'ReadonlyArray']);
const SIZE_MEMBERS = new Set<string | undefined>(['length', 'size']);
const MAX_SOURCES = 6;
const EMPTY_CHECKS = new Set<string | undefined>([
  'isEmpty',
  'isNotEmpty',
  'isNonEmpty',
  'isEmptyArray',
]);
const QUERY_STEPS = new Set<string | undefined>([
  'selectFrom',
  'select',
  'from',
  'createQueryBuilder',
  'subQuery',
]);

function typeKind(context: Context, node: TSESTree.Node): 'tuple' | 'array' | undefined {
  const services = typeServices(context);
  if (services === undefined) {
    return undefined;
  }
  const checker = services.program.getTypeChecker();
  const type = services.getTypeAtLocation(node);
  if (checker.isTupleType(type)) {
    return 'tuple';
  }
  const array =
    checker.isArrayType(type) ||
    (type.isUnion() && type.types.some((member) => checker.isArrayType(member)));
  return array ? 'array' : undefined;
}

function annotationOf(
  context: Context,
  identifier: TSESTree.Identifier,
): TSESTree.TypeNode | undefined {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  const name = definition?.name;
  const annotation =
    name?.type === AST_NODE_TYPES.Identifier ? name.typeAnnotation?.typeAnnotation : undefined;
  if (annotation?.type === AST_NODE_TYPES.TSTypeOperator) {
    return annotation.typeAnnotation;
  }
  return annotation;
}

function hasArrayAnnotation(context: Context, identifier: TSESTree.Identifier): boolean {
  const annotation = annotationOf(context, identifier);
  const reference =
    annotation?.type === AST_NODE_TYPES.TSTypeReference ? annotation.typeName : undefined;
  return ARRAY_ANNOTATIONS.has(annotation?.type) || ARRAY_TYPE_NAMES.has(nameOf(reference));
}

function isArrayMethodResult(target: MaybeNode): boolean {
  const callee =
    target?.type === AST_NODE_TYPES.CallExpression ? unwrapped(target.callee) : undefined;
  if (callee?.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const owner = unwrapped(callee.object);
  const isStatic =
    owner.type === AST_NODE_TYPES.Identifier && ['Array', 'Object'].includes(owner.name);
  return isStatic ? ARRAY_STATICS.has(memberName(callee)) : ARRAY_MAKERS.has(memberName(callee));
}

function isArrayMaking(node: MaybeNode): boolean {
  const target = unwrapped(node);
  if (target?.type === AST_NODE_TYPES.AwaitExpression) {
    return false;
  }
  if (target?.type === AST_NODE_TYPES.ArrayExpression) {
    return target.elements.some((element) => element?.type === AST_NODE_TYPES.SpreadElement);
  }
  return isArrayMethodResult(target);
}

function isSubquery(context: Context, node: TSESTree.Node): boolean {
  const target = unwrapped(node);
  if (isFunctionNode(target) || target.type === AST_NODE_TYPES.TaggedTemplateExpression) {
    return true;
  }
  const value =
    target.type === AST_NODE_TYPES.Identifier ? (constInit(context, target) ?? target) : target;
  return chainSteps(value).steps.some(
    (step) => QUERY_STEPS.has(step.name) && copiedSource(step.call) === undefined,
  );
}

/** Whether `node` holds an array whose length is only known at run time (not a literal or a fixed window). */
export function isRuntimeArray(context: Context, node: TSESTree.Node, evidence: Evidence): boolean {
  const target = unwrapped(node);
  if (isSubquery(context, target) || isFixedList(context, target)) {
    return false;
  }
  if (target.type === AST_NODE_TYPES.ArrayExpression && !isArrayMaking(target)) {
    return false;
  }
  const kind = typeKind(context, target);
  if (kind !== undefined) {
    return kind === 'array';
  }
  if (evidence === 'rows') {
    return hasArrayEvidence(context, target);
  }
  return evidence === 'spread' || EVIDENT_TYPES.includes(target.type);
}

function hasArrayEvidence(context: Context, target: TSESTree.Node): boolean {
  if (target.type === AST_NODE_TYPES.Identifier) {
    return hasArrayAnnotation(context, target) || isArrayMaking(constInit(context, target));
  }
  return isArrayMaking(target);
}

function enclosingFunctions(node: TSESTree.Node): FunctionNode[] {
  return ancestorsOf(node).filter(isFunctionNode);
}

function checkedList(child: TSESTree.Node): MaybeNode {
  if (child.type === AST_NODE_TYPES.MemberExpression) {
    return SIZE_MEMBERS.has(memberName(child)) ? unwrapped(child.object) : undefined;
  }
  return child.type === AST_NODE_TYPES.CallExpression &&
    EMPTY_CHECKS.has(callName(child)) &&
    child.arguments.length === 1
    ? unwrapped(child.arguments[0])
    : undefined;
}

function checkedLists(context: Context, call: TSESTree.CallExpression): Set<string> {
  const lists = enclosingFunctions(call)
    .flatMap((fn) => [...descendants(fn.body)].filter(isNode))
    .map(checkedList)
    .filter((list) => list !== undefined);
  return new Set(lists.map((list) => context.sourceCode.getText(list)));
}

/**
 * The lists that were added to `array` after its size was known, when the code around `call` checks the size of it or
 * of the list it is made from. `undefined` without such a check.
 */
export function checkedParts(
  context: Context,
  call: TSESTree.CallExpression,
  array: TSESTree.Node,
): Parts {
  const checked = checkedLists(context, call);
  const sources: TSESTree.Node[] = [unwrapped(array)];
  const parts: TSESTree.Node[] = [];
  for (const source of sources) {
    if (checked.has(context.sourceCode.getText(source))) {
      return parts;
    }
    const grown = grownParts(context, source);
    const isName = source.type === AST_NODE_TYPES.Identifier;
    const next = isName ? constInit(context, source) : sameSizeSource(source);
    if (grown !== undefined && next !== undefined && sources.length < MAX_SOURCES) {
      appendAll(parts, grown);
      sources.push(next);
    }
  }
  return undefined;
}

/** Whether `call` only gets chunks of a list. */
export function isChunked(context: Context, call: TSESTree.CallExpression): boolean {
  return (
    chunkedLoop(context, call) ||
    enclosingFunctions(call).some(
      (fn) => chunkedCallback(context, fn) || isLimitedLoader(context, fn) || decorated(fn),
    )
  );
}
