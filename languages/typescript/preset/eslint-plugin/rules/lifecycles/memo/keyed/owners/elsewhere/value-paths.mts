import type TypeScript from 'typescript';
import { ts } from '../../../../../typed/typescript-views.mts';
import {
  endsWhenDone,
  functionAround,
  isCall,
  isDroppedCreation,
  isInline,
  isKeptOrDropped,
  isReturned,
  keeps,
  runsAtOnce,
  starts,
  takesIn,
  type Call,
} from './calls.mts';
import { creationBy, localNameOf } from './creation-sites.mts';
import { argumentFor, nameInside } from './types/options.mts';
import { givesBack, isPlainData } from './types/plain-data.mts';
import { boundNames, isClosure, isMadeHere, isNew, usesOf } from './local-names.mts';

type Node = TypeScript.Node;
type Next = { readonly values: readonly Node[]; readonly holders: readonly Node[] };
type Step = Next | undefined;
type Entry = {
  readonly fn: Node;
  readonly parameter: TypeScript.ParameterDeclaration;
};
type Walk = {
  readonly seen: Set<Node>;
  readonly entered: Set<Node>;
  readonly checker: TypeScript.TypeChecker;
};

const ENDS: Next = { values: [], holders: [] };
const LEAVES = undefined;
const PASSING_OPERATORS = new Set([
  ts.SyntaxKind.AmpersandAmpersandToken,
  ts.SyntaxKind.BarBarToken,
  ts.SyntaxKind.CommaToken,
  ts.SyntaxKind.QuestionQuestionToken,
]);
const PASSING = new Set([
  ts.SyntaxKind.ArrayLiteralExpression,
  ts.SyntaxKind.AsExpression,
  ts.SyntaxKind.AwaitExpression,
  ts.SyntaxKind.NonNullExpression,
  ts.SyntaxKind.ObjectLiteralExpression,
  ts.SyntaxKind.ParenthesizedExpression,
  ts.SyntaxKind.PropertyAssignment,
  ts.SyntaxKind.SatisfiesExpression,
  ts.SyntaxKind.ShorthandPropertyAssignment,
  ts.SyntaxKind.SpreadAssignment,
  ts.SyntaxKind.SpreadElement,
  ts.SyntaxKind.TypeAssertionExpression,
]);
const ENDING = new Set([
  ts.SyntaxKind.CaseClause,
  ts.SyntaxKind.DoStatement,
  ts.SyntaxKind.ExpressionStatement,
  ts.SyntaxKind.ForInStatement,
  ts.SyntaxKind.ForOfStatement,
  ts.SyntaxKind.IfStatement,
  ts.SyntaxKind.PostfixUnaryExpression,
  ts.SyntaxKind.PrefixUnaryExpression,
  ts.SyntaxKind.SwitchStatement,
  ts.SyntaxKind.TemplateSpan,
  ts.SyntaxKind.ThrowStatement,
  ts.SyntaxKind.TypeOfExpression,
  ts.SyntaxKind.TypeQuery,
  ts.SyntaxKind.VoidExpression,
  ts.SyntaxKind.WhileStatement,
]);

function goesTo(values: readonly Node[]): Step {
  return { values, holders: [] };
}

function heldBy(holder: Node | undefined): Step {
  return holder && { values: [], holders: [holder] };
}

function namedStep(name: TypeScript.BindingName, near: Node): Step {
  const names = boundNames(name);
  const found = names.map((each) => usesOf(each, near)).filter((uses) => uses !== undefined);
  return found.length < names.length ? LEAVES : goesTo(found.flat());
}

function localStep(object: Node): Step {
  return ts.isIdentifier(object) && isMadeHere(object) ? namedStep(object, object) : LEAVES;
}

function assignedStep(value: Node, target: Node): Step {
  if (ts.isIdentifier(target)) {
    return namedStep(target, target);
  }
  if (!ts.isPropertyAccessExpression(target)) {
    return LEAVES;
  }
  if (target.expression.kind === ts.SyntaxKind.ThisKeyword) {
    return heldBy(ts.findAncestor(target, ts.isClassLike));
  }
  return isClosure(value) ? LEAVES : localStep(target.expression);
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

function receiverOf({ expression, arguments: given }: Call): Node | undefined {
  if (ts.isPropertyAccessExpression(expression) && expression.name.text === 'assign') {
    return given?.[0];
  }
  return ts.isPropertyAccessExpression(expression) ? expression.expression : undefined;
}

function takenStep(call: Call): Step {
  const receiver = receiverOf(call);
  const taken = receiver && localStep(receiver);
  const isTakenAway = taken === undefined && keeps(call) && !isNew(receiver);
  return isTakenAway || ts.isExpressionStatement(call.parent)
    ? taken
    : goesTo([call, ...(taken?.values ?? [])]);
}

function calledFunction(call: Call, checker: TypeScript.TypeChecker) {
  return ts.isIdentifier(call.expression)
    ? checker.getResolvedSignature(call)?.declaration
    : undefined;
}

function enteredBy(value: Node, call: Call, checker: TypeScript.TypeChecker): Entry | undefined {
  const fn = calledFunction(call, checker);
  const parameter = fn?.parameters.find((_, index) => call.arguments?.[index] === value);
  return fn !== undefined &&
    parameter !== undefined &&
    ts.isParameter(parameter) &&
    parameter.dotDotDotToken === undefined &&
    'body' in fn &&
    fn.body !== undefined
    ? { fn, parameter }
    : undefined;
}

function insideStep(value: Node, call: Call, { entered, checker }: Walk): Step {
  const entry = enteredBy(argumentFor(value), call, checker);
  const inside = entry && namedStep(nameInside(value, entry.parameter), entry.parameter);
  if (entry === undefined || inside === undefined) {
    return LEAVES;
  }
  entered.add(entry.fn);
  return goesTo([call, ...inside.values]);
}

function closureStep(value: Node, call: Call, walk: Walk): Step {
  const receiver = receiverOf(call);
  if (receiver !== undefined && walk.seen.has(receiver)) {
    return ENDS;
  }
  if (runsAtOnce(value, call)) {
    return isInline(value) ? ENDS : goesTo([call]);
  }
  if (takesIn(call)) {
    return LEAVES;
  }
  return isKeptOrDropped(call) ? insideStep(value, call, walk) : takenStep(call);
}

function givenStep(value: Node, call: Call, walk: Walk): Step {
  if (isClosure(value) || runsAtOnce(value, call)) {
    return closureStep(value, call, walk);
  }
  if (takesIn(call)) {
    return LEAVES;
  }
  return takenStep(call) ?? insideStep(value, call, walk);
}

function callStep(value: Node, call: Call, walk: Walk): Step {
  if (call.expression !== value) {
    return givenStep(value, call, walk);
  }
  return starts(call) ? LEAVES : ENDS;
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
  return PASSING.has(parent.kind) ? goesTo([parent]) : LEAVES;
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
    return isStatic(parent) ? LEAVES : heldBy(parent.parent);
  }
  return isCall(parent) ? callStep(value, parent, walk) : operandStep(value, parent);
}

function functionStep(value: Node): Step {
  if (ts.isFunctionDeclaration(value) && value.name !== undefined) {
    return namedStep(value.name, value);
  }
  return ts.isObjectLiteralExpression(value.parent) ? goesTo([value.parent]) : LEAVES;
}

function resultsOf(fn: Node): Step {
  const { parent } = fn;
  if (isInline(fn) && isCall(parent)) {
    return goesTo([parent]);
  }
  const name = localNameOf(fn);
  const uses = name === undefined ? undefined : usesOf(name, fn);
  return uses && goesTo(uses.map(creationBy).filter((call) => call !== undefined));
}

function handsOnResult({ parent }: Node): boolean {
  return (
    isCall(parent) &&
    !ts.isExpressionStatement(parent.parent) &&
    !ts.isVoidExpression(parent.parent) &&
    !takesIn(parent) &&
    !keeps(parent)
  );
}

function returnedStep(value: Node, walk: Walk): Step {
  const fn = functionAround(value);
  if (fn === undefined) {
    return LEAVES;
  }
  if (walk.entered.has(fn)) {
    return ENDS;
  }
  const isCallback = isCall(fn.parent) && runsAtOnce(fn, fn.parent);
  return isCallback || handsOnResult(fn) || walk.seen.has(fn) ? resultsOf(fn) : heldBy(fn);
}

function stepFrom(value: Node, walk: Walk): Step {
  if (ts.isFunctionLike(value) && !isInline(value)) {
    return functionStep(value);
  }
  if (isReturned(value)) {
    return returnedStep(value, walk);
  }
  if (isDroppedCreation(value)) {
    return LEAVES;
  }
  return ENDING.has(value.parent.kind) ? ENDS : keptStep(value, walk);
}

function isOver(value: Node, creation: Node, checker: TypeScript.TypeChecker): boolean {
  if (value === creation || ts.isFunctionLike(value)) {
    return false;
  }
  return endsWhenDone(value) ? !givesBack(checker, value, creation) : isPlainData(checker, value);
}

export function holdersOf(
  creation: Node,
  checker: TypeScript.TypeChecker,
): readonly Node[] | undefined {
  const walk = { seen: new Set([creation]), entered: new Set<Node>(), checker };
  const holders: Node[] = [];
  for (const value of walk.seen) {
    const next = isOver(value, creation, checker) ? ENDS : stepFrom(value, walk);
    if (next === undefined) {
      return undefined;
    }
    for (const holder of next.holders) {
      holders.push(holder);
    }
    for (const each of next.values) {
      walk.seen.add(each);
    }
  }
  return holders;
}
