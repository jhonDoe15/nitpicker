import type TypeScript from 'typescript';
import { ts } from '../../../../../../typed/typescript-views.mts';
import {
  endsWhenDone,
  functionAround,
  handsOnResult,
  isCall,
  isDroppedCreation,
  isInline,
  isReturned,
  runsAtOnce,
  starts,
  type Call,
} from '../calls.mts';
import { creationBy, localNameOf } from '../creation-sites.mts';
import { isClosure, usesOf } from '../local-names.mts';
import { givesBack, isPlainData } from '../types/plain-data.mts';
import { callbackStep, givenStep } from './given-values.mts';
import { argumentFor } from './options.mts';
import {
  ENDING,
  ENDS,
  UNKNOWN,
  goesTo,
  heldBy,
  localStep,
  namedStep,
  PASSING,
  PASSING_OPERATORS,
  type Next,
  type Step,
  type Walk,
} from './steps.mts';

type Node = TypeScript.Node;

function assignedStep(value: Node, target: Node): Step {
  if (ts.isIdentifier(target)) {
    return namedStep(target, target);
  }
  if (!(ts.isPropertyAccessExpression(target) || ts.isElementAccessExpression(target))) {
    return UNKNOWN;
  }
  if (target.expression.kind === ts.SyntaxKind.ThisKeyword) {
    return heldBy(ts.findAncestor(target, ts.isClassLike));
  }
  const step = localStep(target.expression);
  return isClosure(value) && step !== 'kept' ? UNKNOWN : step;
}

function binaryStep(value: Node, parent: TypeScript.BinaryExpression): Step {
  const operator = parent.operatorToken.kind;
  if (PASSING_OPERATORS.has(operator)) {
    return goesTo([parent]);
  }
  const isAssigned =
    parent.right === value &&
    operator >= ts.SyntaxKind.FirstAssignment &&
    operator <= ts.SyntaxKind.LastAssignment;
  return isAssigned ? assignedStep(value, parent.left) : ENDS;
}

function callStep(value: Node, call: Call, walk: Walk): Step {
  if (call.expression !== value) {
    return givenStep(value, call, walk);
  }
  return starts(call) && !isClosure(value) ? 'kept' : ENDS;
}

function operandStep(value: Node, parent: Node): Step {
  if (ts.isBinaryExpression(parent)) {
    return binaryStep(value, parent);
  }
  if (ts.isPropertyAccessExpression(parent) || ts.isElementAccessExpression(parent)) {
    return parent.expression === value ? goesTo([parent]) : ENDS;
  }
  if (ts.isConditionalExpression(parent)) {
    return parent.condition === value ? ENDS : goesTo([parent]);
  }
  return PASSING.has(parent.kind) ? goesTo([parent]) : UNKNOWN;
}

function isStatic({ modifiers }: TypeScript.PropertyDeclaration): boolean {
  return modifiers?.some(({ kind }) => kind === ts.SyntaxKind.StaticKeyword) ?? false;
}

function keptStep(value: Node, walk: Walk): Step {
  const { parent } = argumentFor(value);
  if (ts.isVariableDeclaration(parent) || ts.isParameter(parent)) {
    return namedStep(parent.name, value);
  }
  if (ts.isPropertyDeclaration(parent)) {
    return isStatic(parent) ? 'kept' : heldBy(parent.parent);
  }
  return isCall(parent) ? callStep(value, parent, walk) : operandStep(value, parent);
}

function functionStep(value: Node): Step {
  if (ts.isFunctionDeclaration(value) && value.name !== undefined) {
    return namedStep(value.name, value);
  }
  return ts.isObjectLiteralExpression(value.parent) ? goesTo([value.parent]) : UNKNOWN;
}

function resultsOf(fn: Node, walk: Walk): Step {
  const { parent } = fn;
  if (isInline(fn) && isCall(parent)) {
    return callbackStep(fn, parent, walk);
  }
  const name = localNameOf(fn);
  if (name === undefined) {
    return heldBy(fn);
  }
  const uses = usesOf(name, fn);
  return uses === undefined
    ? 'kept'
    : goesTo(uses.map(creationBy).filter((call) => call !== undefined));
}

function returnedStep(value: Node, walk: Walk): Step {
  const fn = functionAround(value);
  if (fn === undefined) {
    return UNKNOWN;
  }
  if (walk.entered.has(fn)) {
    return ENDS;
  }
  const isCallback = isCall(fn.parent) && runsAtOnce(fn, fn.parent);
  return isCallback || handsOnResult(fn) || walk.seen.has(fn) ? resultsOf(fn, walk) : heldBy(fn);
}

function stepFrom(value: Node, walk: Walk): Step {
  if (ts.isFunctionLike(value) && !isInline(value)) {
    return functionStep(value);
  }
  if (isReturned(value)) {
    return returnedStep(value, walk);
  }
  if (isDroppedCreation(value)) {
    return UNKNOWN;
  }
  return ENDING.has(value.parent.kind) ? ENDS : keptStep(value, walk);
}

function isOver(value: Node, creation: Node, checker: TypeScript.TypeChecker): boolean {
  if (value === creation || ts.isFunctionLike(value)) {
    return false;
  }
  return endsWhenDone(value) ? !givesBack(checker, value, creation) : isPlainData(checker, value);
}

function settle({ seen, guessed }: Walk, value: Node): void {
  if (guessed.delete(value)) {
    seen.delete(value);
  }
  seen.add(value);
}

function guess({ seen, guessed }: Walk, value: Node): void {
  if (!seen.has(value)) {
    guessed.add(value);
    seen.add(value);
  }
}

function follow(walk: Walk, { values, guesses }: Next, isGuess: boolean): void {
  for (const value of values) {
    if (isGuess) {
      guess(walk, value);
    } else {
      settle(walk, value);
    }
  }
  for (const value of guesses) {
    guess(walk, value);
  }
}

function addHolders(kept: Node[], next: Next, isGuess: boolean): void {
  for (const holder of isGuess ? [] : next.holders) {
    kept.push(holder);
  }
}

export function holdersOf(
  creation: Node,
  checker: TypeScript.TypeChecker,
): readonly Node[] | undefined {
  const entered = new Set<Node>();
  const walk: Walk = {
    seen: new Set([creation]),
    guessed: new Set(),
    entered,
    enter: (fn) => {
      entered.add(fn);
    },
    checker,
  };
  const kept: Node[] = [];
  for (const value of walk.seen) {
    const isGuess = walk.guessed.has(value);
    const next = isOver(value, creation, checker) ? ENDS : stepFrom(value, walk);
    if (next === 'kept' || (next === UNKNOWN && !isGuess)) {
      return undefined;
    }
    if (next !== UNKNOWN) {
      follow(walk, next, isGuess);
      addHolders(kept, next, isGuess);
    }
  }
  return kept;
}
