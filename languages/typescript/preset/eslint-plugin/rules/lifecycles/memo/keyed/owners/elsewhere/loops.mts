import type TypeScript from 'typescript';
import { descendantsOf, ts } from '../../../../../typed/typescript-views.mts';
import { calledName, functionAround, takesIn } from './calls.mts';

type Node = TypeScript.Node;

const STOPS = /abort|cancel|clos(?:e|ing)|destroy|dispos|running|shut|stop/iu;
const NEVER_DONE = /consum|event|follow|messag|poll|tail|tick/iu;
const FLAGS = new Set([
  ts.SyntaxKind.Identifier,
  ts.SyntaxKind.PropertyAccessExpression,
  ts.SyntaxKind.PrefixUnaryExpression,
  ts.SyntaxKind.ThisKeyword,
]);

function isStopFlag(test: Node): boolean {
  return (
    STOPS.test(test.getText()) &&
    [test, ...descendantsOf(test)].every(({ kind }) => FLAGS.has(kind))
  );
}

function isBreakable(node: Node): boolean {
  return ts.isIterationStatement(node, false) || ts.isSwitchStatement(node);
}

function isOnStop(node: Node, loop: Node): boolean {
  const choice = ts.findAncestor(node, (each) => each === loop || ts.isIfStatement(each));
  return choice !== undefined && ts.isIfStatement(choice) && isStopFlag(choice.expression);
}

function isExit(node: Node, loop: Node): boolean {
  return (
    ts.isReturnStatement(node) ||
    (ts.isBreakStatement(node) &&
      (node.label !== undefined || ts.findAncestor(node.parent, isBreakable) === loop))
  );
}

function leavesLoop(node: Node, loop: Node): boolean {
  return (
    isExit(node, loop) && functionAround(node) === functionAround(loop) && !isOnStop(node, loop)
  );
}

function endsByItself(source: Node): boolean {
  return (
    ts.isCallExpression(source) &&
    ts.isIdentifier(source.expression) &&
    !takesIn(source) &&
    !NEVER_DONE.test(calledName(source))
  );
}

function isEndlessWhile({ expression }: TypeScript.WhileStatement | TypeScript.DoStatement) {
  return expression.kind === ts.SyntaxKind.TrueKeyword || isStopFlag(expression);
}

function isEndless(node: Node): boolean {
  if (ts.isWhileStatement(node) || ts.isDoStatement(node)) {
    return isEndlessWhile(node);
  }
  return ts.isForOfStatement(node)
    ? node.awaitModifier !== undefined && !endsByItself(node.expression)
    : ts.isForStatement(node) && node.condition === undefined;
}

export function isEndlessLoop(node: Node): boolean {
  return isEndless(node) && !descendantsOf(node).some((each) => leavesLoop(each, node));
}
