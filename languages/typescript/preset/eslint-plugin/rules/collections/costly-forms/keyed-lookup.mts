import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { variableNamed, type SourceCode } from '../../typed/node-views.mts';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';
import { calledMember, memberName, outerOf, unwrapped } from './repeated-runs.mts';
import { movesMeanwhile } from './scans/moving.mts';
import { isDedupeComparison } from './receivers/read-only-uses.mts';
import { sourceOf } from './receivers/sources.mts';
import { readsElement } from './scans/fixed-repeats.mts';
import { isRepeated } from './scans/repetition.mts';
import {
  callbackComparison,
  isPlainComparison,
  itemOf,
  type Comparison,
} from './matches/comparison.mts';
import { lodashLookup } from './matches/lodash.mts';

type Finding = TSESLint.ReportDescriptor<'lookupInLoop' | 'groupInLoop'> & {
  readonly fixable: boolean;
};

const { DefinitionType } = TSESLint.Scope;

const FILTER = 'filter';
const LOOKUPS = new Set([FILTER, 'find', 'findIndex', 'findLast', 'findLastIndex', 'some']);

type Searched = { readonly list: TSESTree.Node; readonly compared: readonly TSESTree.Node[] };

function walks(sourceCode: SourceCode, fn: FunctionNode, list: TSESTree.Node): boolean {
  const call = fn.parent;
  const receiver =
    call.type === AST_NODE_TYPES.CallExpression ? calledMember(call)?.object : undefined;
  const searched = sourceCode.getText(list);
  return [receiver, fn.params[2]].some(
    (walked) => walked !== undefined && sourceCode.getText(walked) === searched,
  );
}

function isWalked(sourceCode: SourceCode, fn: TSESTree.Node, searched: Searched): boolean {
  if (!isFunction(fn) || !walks(sourceCode, fn, searched.list)) {
    return false;
  }
  const read = itemOf(fn.params[0]);
  return read !== undefined && searched.compared.every((value) => read.isUsedBy(value));
}

export function isDedupe(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  searched: Searched,
): boolean {
  function isIndexParameter(identifier: TSESTree.Identifier): boolean {
    const definition = variableNamed(sourceCode, identifier)?.defs[0];
    return (
      definition?.type === DefinitionType.Parameter &&
      'params' in definition.node &&
      definition.node.params[1] === definition.name &&
      isWalked(sourceCode, definition.node, searched)
    );
  }
  return [call, ...readsOfHolder(sourceCode, call)].some((node) =>
    isDedupeComparison(node, isIndexParameter),
  );
}

function readsOfHolder(sourceCode: SourceCode, call: TSESTree.CallExpression): TSESTree.Node[] {
  const { parent } = outerOf(call);
  if (parent?.type !== AST_NODE_TYPES.VariableDeclarator) {
    return [];
  }
  const [variable] = sourceCode.getDeclaredVariables(parent);
  return variable?.references.map(({ identifier }) => identifier as TSESTree.Node) ?? [];
}

type LookupCall = {
  readonly list: TSESTree.Node;
  readonly method: string;
  readonly comparison: Comparison;
  readonly plain: boolean;
};

function memberLookup(call: TSESTree.CallExpression): LookupCall | undefined {
  const callee = unwrapped(call.callee);
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const method = memberName(callee) ?? '';
  const [argument, more] = call.arguments;
  if (!LOOKUPS.has(method) || argument === undefined || more !== undefined) {
    return undefined;
  }
  const comparison = callbackComparison(argument);
  const plain = comparison !== undefined && isPlainComparison(argument);
  return comparison && { list: unwrapped(callee.object), method, comparison, plain };
}

function lookupCall(sourceCode: SourceCode, call: TSESTree.CallExpression): LookupCall | undefined {
  const lodash = lodashLookup(sourceCode, call);
  return lodash === undefined ? memberLookup(call) : { ...lodash, plain: false };
}

function isUnhelped(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  { list, method, comparison, boundary }: LookupCall & { readonly boundary: TSESTree.Node },
): boolean {
  if (!isRepeated(sourceCode, call, boundary)) {
    return true;
  }
  if (isDedupe(sourceCode, call, { list, compared: comparison.compared })) {
    return true;
  }
  if (movesMeanwhile(sourceCode, { node: call, boundary, list, method }, comparison)) {
    return true;
  }
  return (
    method === FILTER &&
    !comparison.compared.some((compared) => readsElement(sourceCode, compared, call))
  );
}

export function keyedLookup(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): Finding | undefined {
  const lookup = lookupCall(sourceCode, call);
  const source = lookup && sourceOf(sourceCode, lookup.list);
  if (!lookup || !source) {
    return undefined;
  }
  if (isUnhelped(sourceCode, call, { ...lookup, boundary: source.boundary })) {
    return undefined;
  }
  const { method, comparison } = lookup;
  return {
    node: call,
    messageId: method === FILTER ? 'groupInLoop' : 'lookupInLoop',
    data: { name: source.name, method, key: comparison.keys.join(' and ') },
    fixable: lookup.plain && source.plain,
  };
}
