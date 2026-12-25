import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName } from '../../collections/costly-forms/repeated-runs.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { soleReturnedValue, unwrapped, isFunction } from '../../typed/syntax-views.mts';
import { isFsRead } from '../early-exits/pure-work.mts';
import { chainEnd } from '../../../../../../../shared/traversal.mts';

const READS = new Set(['readFile', 'readFileSync', 'readJson', 'readJsonSync']);

function isGlobalJson(sourceCode: SourceCode, owner: TSESTree.Node | undefined): boolean {
  if (owner?.type !== AST_NODE_TYPES.Identifier || owner.name !== 'JSON') {
    return false;
  }
  const variable = variableNamed(sourceCode, owner);
  return variable === undefined || variable.defs.length === 0;
}

export function isJsonParse(sourceCode: SourceCode, callee: TSESTree.Node): boolean {
  const owner =
    callee.type === AST_NODE_TYPES.MemberExpression ? unwrapped(callee.object) : undefined;
  return isGlobalJson(sourceCode, owner) && memberName(callee) === 'parse';
}

function isReadCall(sourceCode: SourceCode, callee: TSESTree.Node): boolean {
  return isFsRead(sourceCode, callee, READS);
}

function parsedOrAwaited(
  sourceCode: SourceCode,
  value: TSESTree.Node,
): TSESTree.Node | boolean | undefined {
  if (value.type === AST_NODE_TYPES.AwaitExpression) {
    return value.argument;
  }
  if (value.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = unwrapped(value.callee);
  return isJsonParse(sourceCode, callee) ? value.arguments[0] : isReadCall(sourceCode, callee);
}

export function isInputRead(sourceCode: SourceCode, node: TSESTree.Node | undefined): boolean {
  if (node === undefined) {
    return false;
  }
  const end = chainEnd(node, (item) => {
    const step = parsedOrAwaited(sourceCode, unwrapped(item));
    return typeof step === 'boolean' ? undefined : step;
  });
  return parsedOrAwaited(sourceCode, unwrapped(end)) === true;
}

export function readsPerElement(sourceCode: SourceCode, fn: TSESTree.Node | undefined): boolean {
  return fn !== undefined && isFunction(fn) && isInputRead(sourceCode, soleReturnedValue(fn));
}

export function isLiteralList(node: TSESTree.Node): boolean {
  return unwrapped(node).type === AST_NODE_TYPES.ArrayExpression;
}
