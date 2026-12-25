import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { variableNamed, type SourceCode } from '../../typed/node-views.mts';
import { isFunction } from '../../typed/syntax-views.mts';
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

function isWalked(
  sourceCode: SourceCode,
  fn: TSESTree.Node,
  { list, compared }: Searched,
): boolean {
  const call = fn.parent;
  if (!isFunction(fn) || call?.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const searched = sourceCode.getText(list);
  const receiver = calledMember(call)?.object;
  const [item, , all] = fn.params;
  const walksSearched =
    (receiver !== undefined && sourceCode.getText(receiver) === searched) ||
    (all !== undefined && sourceCode.getText(all) === searched);
  const read = item === undefined ? undefined : itemOf(item);
  return walksSearched && read !== undefined && compared.every((value) => read.isUsedBy(value));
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

function lookupCall(sourceCode: SourceCode, call: TSESTree.CallExpression): LookupCall | undefined {
  const lodash = lodashLookup(sourceCode, call);
  if (lodash !== undefined) {
    return { ...lodash, plain: false };
  }
  const callee = unwrapped(call.callee);
  const method = callee.type === AST_NODE_TYPES.MemberExpression ? memberName(callee) : undefined;
  const [argument, more] = call.arguments;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    method === undefined ||
    !LOOKUPS.has(method) ||
    argument === undefined ||
    more !== undefined
  ) {
    return undefined;
  }
  const comparison = callbackComparison(argument);
  return (
    comparison && {
      list: unwrapped(callee.object),
      method,
      comparison,
      plain: isPlainComparison(argument),
    }
  );
}

export function keyedLookup(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): Finding | undefined {
  const lookup = lookupCall(sourceCode, call);
  if (lookup === undefined) {
    return undefined;
  }
  const { list, method, comparison } = lookup;
  const source = sourceOf(sourceCode, list);
  if (
    source === undefined ||
    !isRepeated(sourceCode, call, source.boundary) ||
    isDedupe(sourceCode, call, { list, compared: comparison.compared }) ||
    movesMeanwhile(
      sourceCode,
      { node: call, boundary: source.boundary, list, method },
      comparison,
    ) ||
    (method === FILTER &&
      !comparison.compared.some((compared) => readsElement(sourceCode, compared, call)))
  ) {
    return undefined;
  }
  return {
    node: call,
    messageId: method === FILTER ? 'groupInLoop' : 'lookupInLoop',
    data: { name: source.name, method, key: comparison.keys.join(' and ') },
    fixable: lookup.plain && source.plain,
  };
}
