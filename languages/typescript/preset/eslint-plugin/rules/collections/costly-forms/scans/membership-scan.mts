import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  contains,
  variableNamed,
  type SourceCode,
} from '../../../typed/node-views.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { sourceOf, unchangedBoundary, type Source } from '../receivers/sources.mts';
import { isDedupeComparison } from '../receivers/read-only-uses.mts';
import {
  calledMember,
  memberName,
  repeats,
  returnedExpression,
  someNode,
  unwrapped,
} from '../repeated-runs.mts';
import { isShortList } from '../receivers/written/short-lists.mts';
import { readsElement } from './fixed-repeats.mts';
import { isRepeated } from './repetition.mts';

type Finding = TSESLint.ReportDescriptor<'scanInLoop'>;

const { DefinitionType } = TSESLint.Scope;

const SCANS = new Set(['includes', 'indexOf']);
const DERIVING_STEPS = new Set(['filter', 'flatMap', 'map']);
function isDerivedList(init: TSESTree.Node): boolean {
  const value = unwrapped(init);
  if (value.type === AST_NODE_TYPES.ArrayExpression) {
    return (
      value.elements.length > 0 &&
      value.elements.every((element) => element?.type === AST_NODE_TYPES.SpreadElement)
    );
  }
  if (value.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = unwrapped(value.callee);
  const [callback] = value.arguments;
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    DERIVING_STEPS.has(memberName(callee) ?? '') &&
    callback !== undefined &&
    isFunction(callback)
  );
}

function isIndexParameter(sourceCode: SourceCode, identifier: TSESTree.Identifier): boolean {
  const definition = variableNamed(sourceCode, identifier)?.defs[0];
  return (
    definition?.type === DefinitionType.Parameter &&
    'params' in definition.node &&
    definition.node.params[1] === definition.name
  );
}

function memoized(init: TSESTree.Node): TSESTree.Node | undefined {
  const value = unwrapped(init);
  if (value.type !== AST_NODE_TYPES.CallExpression) {
    return value;
  }
  const callee = unwrapped(value.callee);
  const name = callee.type === AST_NODE_TYPES.MemberExpression ? memberName(callee) : undefined;
  const memo =
    name === 'useMemo' || (callee.type === AST_NODE_TYPES.Identifier && callee.name === 'useMemo');
  return memo ? returnedExpression(value.arguments[0]) : value;
}

function isArrayBinding(sourceCode: SourceCode, receiver: TSESTree.Identifier): boolean {
  const definition = variableNamed(sourceCode, receiver)?.defs[0];
  if (definition?.type !== DefinitionType.Variable || definition.node.init === null) {
    return false;
  }
  const list = memoized(definition.node.init);
  return list !== undefined && isDerivedList(list);
}

function changesPerPass(
  sourceCode: SourceCode,
  callback: TSESTree.Node,
  call: TSESTree.Node,
): boolean {
  const owner = ancestorsOf(call).find(repeats);
  return someNode(callback, (child) => {
    if (child.type !== AST_NODE_TYPES.Identifier) {
      return false;
    }
    const name = variableNamed(sourceCode, child)?.defs[0]?.name;
    return (
      name !== undefined &&
      owner !== undefined &&
      contains(owner, name) &&
      !contains(callback, name)
    );
  });
}

type Mapping = { readonly object: TSESTree.Node; readonly callback: TSESTree.Node };

function mappingOf(mapped: TSESTree.Node): Mapping | undefined {
  if (mapped.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const callee = calledMember(mapped);
  const [callback] = mapped.arguments;
  return callee && memberName(callee) === 'map' && callback && isFunction(callback)
    ? { object: callee.object, callback }
    : undefined;
}

function mappedSource(sourceCode: SourceCode, mapped: TSESTree.Node): Source | undefined {
  const found = mappingOf(mapped);
  if (!found || isShortList(sourceCode, found.object)) {
    return undefined;
  }
  if (changesPerPass(sourceCode, found.callback, mapped)) {
    return undefined;
  }
  const boundary = unchangedBoundary(sourceCode, found.object);
  return boundary && { boundary, plain: false, name: sourceCode.getText(mapped) };
}

type Scan = {
  readonly receiver: TSESTree.Node;
  readonly method: string;
  readonly value: TSESTree.Expression;
};

function soleValue(call: TSESTree.CallExpression): TSESTree.Expression | undefined {
  const [value] = call.arguments;
  return call.arguments.length === 1 && value?.type !== AST_NODE_TYPES.SpreadElement
    ? value
    : undefined;
}

function scanCall(call: TSESTree.CallExpression): Scan | undefined {
  const callee = unwrapped(call.callee);
  const method = callee.type === AST_NODE_TYPES.MemberExpression ? memberName(callee) : undefined;
  const value = soleValue(call);
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    method === undefined ||
    !SCANS.has(method) ||
    value === undefined
  ) {
    return undefined;
  }
  return { receiver: unwrapped(callee.object), method, value };
}

function scannedSource(sourceCode: SourceCode, receiver: TSESTree.Node): Source | undefined {
  if (receiver.type !== AST_NODE_TYPES.Identifier) {
    return mappedSource(sourceCode, receiver);
  }
  return isArrayBinding(sourceCode, receiver) ? sourceOf(sourceCode, receiver) : undefined;
}

export function membershipScan(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): Finding | undefined {
  const scan = scanCall(call);
  const source = scan && scannedSource(sourceCode, scan.receiver);
  if (
    scan === undefined ||
    source === undefined ||
    !isRepeated(sourceCode, call, source.boundary) ||
    !readsElement(sourceCode, scan.value, call) ||
    isDedupeComparison(call, (identifier) => isIndexParameter(sourceCode, identifier))
  ) {
    return undefined;
  }
  return {
    node: call,
    messageId: 'scanInLoop',
    data: { name: source.name, method: scan.method, value: sourceCode.getText(scan.value) },
  };
}
