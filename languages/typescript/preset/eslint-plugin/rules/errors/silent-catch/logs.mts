import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { awaited } from './support/awaited.mts';
import { tellsApart } from './kinds.mts';
import { localFunction } from './support/local-functions.mts';
import { isLogger } from './support/loggers.mts';
import { lastName, subtree } from './support/names.mts';
import { collectsLocally, localVariable } from './support/scope.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import type { FunctionNode } from '../../typed/syntax-views.mts';

const LOG_HELPER = /^log(?:$|[A-Z_0-9])/u;
const AND_WORD = /(?:And|Or)(?:[A-Z]|$)|_(?:and|or)_/u;
export const CONVERTER = new RegExp(
  [
    '^(?:String|stringify|inspect|format|errorMessage|messageOf|errorToString|ensureError',
    '|normalizeError|(?:to|as|get|format|extract|serialize|stringify|describe)',
    '\\w*(?:Error|Message|String|Stack))$',
  ].join(''),
  'u',
);

type Claim = {
  readonly node: TSESTree.Node;
  readonly within: TSESTree.Node;
  readonly helper: FunctionNode | undefined;
};

type Search = { readonly sourceCode: SourceCode; readonly seen: Set<TSESTree.Node> };

function callClaims(search: Search, call: TSESTree.CallExpression): Claim[] | undefined {
  if (isLogger(search.sourceCode, call)) {
    return [];
  }
  const local = localFunction(search.sourceCode, call);
  if (local === undefined) {
    const name = lastName(call.callee) ?? '';
    return LOG_HELPER.test(name) && !AND_WORD.test(name) ? [] : undefined;
  }
  if (search.seen.has(local)) {
    return [];
  }
  search.seen.add(local);
  return [{ node: local.body, within: local, helper: local }];
}

function effectClaims(search: Search, claim: Claim): Claim[] | undefined {
  const effect = awaited(claim.node);
  if (effect.type === AST_NODE_TYPES.CallExpression) {
    return collectsLocally(search.sourceCode, effect, claim.within)
      ? []
      : callClaims(search, effect);
  }
  if (effect.type === AST_NODE_TYPES.AssignmentExpression) {
    return localVariable(search.sourceCode, effect.left, claim.within) === undefined
      ? undefined
      : [];
  }
  return effect.type === AST_NODE_TYPES.UpdateExpression &&
    localVariable(search.sourceCode, effect.argument, claim.within) !== undefined
    ? []
    : undefined;
}

function converts(call: TSESTree.CallExpression): boolean {
  const name = lastName(call.callee) ?? '';
  return CONVERTER.test(name) || name === 'join' || name === 'trim';
}

function computingClaims(search: Search, claim: Claim): Claim[] | undefined {
  const claims: Claim[] = [];
  for (const node of subtree(claim.node)) {
    if (node.type !== AST_NODE_TYPES.CallExpression) {
      continue;
    }
    if (converts(node) || collectsLocally(search.sourceCode, node, claim.within)) {
      continue;
    }
    const found = callClaims(search, node);
    if (found === undefined) {
      return undefined;
    }
    for (const next of found) {
      claims.push(next);
    }
  }
  return claims;
}

function ifClaims(claim: Claim, node: TSESTree.IfStatement): Claim[] | undefined {
  if (claim.helper !== undefined && tellsApart(node.test, claim.helper)) {
    return undefined;
  }
  const branches = [node.consequent, node.alternate]
    .filter((each) => each !== null)
    .map((child): Claim => ({ ...claim, node: child }));
  return branches;
}

function statementClaims(search: Search, claim: Claim): Claim[] | undefined {
  const { node } = claim;
  function under(child: TSESTree.Node): Claim {
    return { ...claim, node: child };
  }
  if (node.type === AST_NODE_TYPES.BlockStatement) {
    return node.body.map(under);
  }
  if (node.type === AST_NODE_TYPES.ExpressionStatement) {
    return effectClaims(search, under(node.expression));
  }
  if (node.type === AST_NODE_TYPES.VariableDeclaration) {
    return computingClaims(search, claim);
  }
  if (node.type === AST_NODE_TYPES.IfStatement) {
    return ifClaims(claim, node);
  }
  return endingClaims(search, claim);
}

function endingClaims(search: Search, claim: Claim): Claim[] | undefined {
  const { node } = claim;
  if (node.type === AST_NODE_TYPES.ReturnStatement) {
    return claim.helper !== undefined && node.argument === null ? [] : undefined;
  }
  return node.type === AST_NODE_TYPES.EmptyStatement ? [] : effectClaims(search, claim);
}

function allHold(search: Search, first: Claim[]): boolean {
  const pending = [...first];
  for (const claim of pending) {
    const found = statementClaims(search, claim);
    if (found === undefined) {
      return false;
    }
    for (const next of found) {
      pending.push(next);
    }
  }
  return true;
}

export function isLog(sourceCode: SourceCode, call: TSESTree.CallExpression): boolean {
  const search: Search = { sourceCode, seen: new Set() };
  const claims = callClaims(search, call);
  return claims !== undefined && allHold(search, claims);
}

export function branchesLog(
  sourceCode: SourceCode,
  branch: TSESTree.Node,
  within: TSESTree.Node,
): boolean {
  return allHold({ sourceCode, seen: new Set() }, [{ node: branch, within, helper: undefined }]);
}
