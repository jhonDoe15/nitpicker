import type TypeScript from 'typescript';
import { ts } from '../../../../../typed/typescript-views.mts';

type Node = TypeScript.Node;
export type Call = TypeScript.CallExpression | TypeScript.NewExpression;

const STARTS =
  /^(?:boot|bootstrap|connect|launch|listen|login|schedule|serve|start|watch)(?![a-z])/u;
const TAKES_IN =
  /^(?:addEventListener|addListener|install|mount|on|once|register|setInterval|subscribe|use)(?![a-z])/u;
const MAKES = /^(?:build|create|init|initialize|make|new|open|setup)(?![a-z])/u;
const KEEPS =
  /^_?(?:add|append|assign|attach|bind|enqueue|getOr|keep|manage|provide|push|register|set|track|unshift)(?![a-z])/u;
const GETS_OR_KEEPS = /^getOr(?![a-z])/u;
const KEEPS_RESULT =
  /^(?:cache|get|memo|memoize|once|remember|scoped|share|shared|singleton|wrap)(?![a-z])/u;
const RUNS_AT_ONCE =
  /^(?:every|filter|find|findIndex|flatMap|forEach|from|map|reduce|some|sort|toSorted)$/u;

export function isCall(node: Node): node is Call {
  return ts.isCallExpression(node) || ts.isNewExpression(node);
}

export function isInline(node: Node): boolean {
  return ts.isArrowFunction(node) || ts.isFunctionExpression(node);
}

export function calledName({ expression }: Call): string {
  const name = ts.isPropertyAccessExpression(expression) ? expression.name : expression;
  return ts.isIdentifier(name) ? name.text : '';
}

export function starts(call: Call): boolean {
  return STARTS.test(calledName(call));
}

export function takesIn(call: Call): boolean {
  return starts(call) || TAKES_IN.test(calledName(call));
}

export function keeps(call: Call): boolean {
  const isMethod = ts.isPropertyAccessExpression(call.expression);
  return (isMethod ? KEEPS : GETS_OR_KEEPS).test(calledName(call));
}

export function keepsResult(call: Call): boolean {
  return ts.isPropertyAccessExpression(call.expression) && KEEPS_RESULT.test(calledName(call));
}

export function isDroppedCreation(value: Node): boolean {
  const { parent } = value;
  return (
    ts.isNewExpression(value) && (ts.isExpressionStatement(parent) || ts.isVoidExpression(parent))
  );
}

export function runsAtOnce(value: Node, call: Call): boolean {
  return RUNS_AT_ONCE.test(calledName(call)) && call.expression !== value;
}

export function functionAround(node: Node): Node | undefined {
  return ts.findAncestor(node.parent, ts.isFunctionLike);
}

export function isReturned(value: Node): boolean {
  const { parent } = value;
  return ts.isReturnStatement(parent) || (ts.isArrowFunction(parent) && parent.body === value);
}

function isAsync(fn: Node | undefined): boolean {
  return (
    fn !== undefined &&
    ts.canHaveModifiers(fn) &&
    (ts.getModifiers(fn) ?? []).some(({ kind }) => kind === ts.SyntaxKind.AsyncKeyword)
  );
}

function isWaitedFor(value: Node): boolean {
  return (
    ts.isAwaitExpression(value.parent) || (isReturned(value) && isAsync(functionAround(value)))
  );
}

export function endsWhenDone(value: Node): value is TypeScript.CallExpression {
  return ts.isCallExpression(value) && !MAKES.test(calledName(value)) && isWaitedFor(value);
}

export function isKeptOrDropped({ parent }: Call): boolean {
  return (
    ts.isVariableDeclaration(parent) ||
    ts.isPropertyDeclaration(parent) ||
    ts.isBinaryExpression(parent) ||
    ts.isVoidExpression(parent) ||
    ts.isExpressionStatement(parent)
  );
}

export function handsOnResult({ parent }: Node): boolean {
  return (
    isCall(parent) &&
    !ts.isExpressionStatement(parent.parent) &&
    !ts.isVoidExpression(parent.parent) &&
    !takesIn(parent) &&
    !keeps(parent)
  );
}
