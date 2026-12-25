import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import type { FileContext } from '../../../typed/node-views.mts';
import { isAssignmentTarget } from '../receivers/read-only-uses.mts';
import { isChangedThroughNames } from '../receivers/written/growth/growth.mts';
import { namesGiven } from '../receivers/written/growth/handed-on.mts';
import { methodCallOn, outerOf } from '../repeated-runs.mts';

const READING: ReadonlySet<string | undefined> = new Set([
  'at',
  'charAt',
  'concat',
  'endsWith',
  'entries',
  'every',
  'filter',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
  'flat',
  'flatMap',
  'forEach',
  'format',
  'get',
  'getTime',
  'has',
  'includes',
  'indexOf',
  'join',
  'keys',
  'lastIndexOf',
  'localeCompare',
  'map',
  'match',
  'matchAll',
  'padEnd',
  'padStart',
  'reduce',
  'reduceRight',
  'replace',
  'replaceAll',
  'slice',
  'some',
  'split',
  'startsWith',
  'substring',
  'test',
  'toLowerCase',
  'toReversed',
  'toSorted',
  'toSpliced',
  'toString',
  'toUpperCase',
  'trim',
  'trimEnd',
  'trimStart',
  'valueOf',
  'values',
  'with',
]);
const WRITING = new Set(['Object.assign', 'Object.defineProperty']);

function isStatement(call: TSESTree.Node): boolean {
  const awaited = chainOf<TSESTree.Node>(call, (node) => {
    const { parent } = outerOf(node);
    return parent?.type === AST_NODE_TYPES.AwaitExpression ? parent : undefined;
  });
  return awaited.some((node) => outerOf(node).parent?.type === AST_NODE_TYPES.ExpressionStatement);
}

function isHandedOver(module: FileContext, part: TSESTree.Node): boolean {
  const outer = outerOf(part);
  const call = outer.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression || call.callee === outer) {
    return false;
  }
  if (WRITING.has(module.sourceCode.getText(call.callee))) {
    return call.arguments[0] === outer;
  }
  return (
    call.callee.type === AST_NODE_TYPES.Identifier &&
    isStatement(call) &&
    namesGiven(module, outer).length === 0
  );
}

function isChange(module: FileContext, part: TSESTree.Node): boolean {
  const method = methodCallOn(part);
  if (method?.call !== undefined) {
    return !READING.has(method.name);
  }
  return (
    isAssignmentTarget(part) ||
    (method === undefined ? isHandedOver(module, part) : isAssignmentTarget(method.member))
  );
}

export function changesWithin(
  module: FileContext,
  name: TSESTree.Identifier,
  within?: TSESTree.Node,
): boolean {
  const variable = variableNamed(module.sourceCode, name);
  return (
    variable !== undefined &&
    isChangedThroughNames(module, variable, {
      isChange: (part) => isChange(module, part),
      within,
    })
  );
}
