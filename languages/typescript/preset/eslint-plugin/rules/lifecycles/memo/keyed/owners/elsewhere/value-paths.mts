import type TypeScript from 'typescript';
import { ts } from '../../../../../typed/typescript-views.mts';
import {
  endsWhenDone,
  functionAround,
  isCall,
  isInline,
  isKeptOrDropped,
  isReturned,
  runsAtOnce,
  starts,
  takesIn,
  type Call,
} from './calls.mts';
import { creationBy, nameOfMaker } from './creation-sites.mts';
import { boundNames, isClosure, isMadeHere, usesOf } from './local-names.mts';

type Node = TypeScript.Node;
type Next = { readonly values: readonly Node[]; readonly holders: readonly Node[] };
type Step = Next | undefined;
type Seen = ReadonlySet<Node>;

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

function receiverOf({ expression }: Call): Node | undefined {
  return ts.isPropertyAccessExpression(expression) ? expression.expression : undefined;
}

function takenStep(call: Call): Step {
  const receiver = receiverOf(call);
  const taken = receiver && localStep(receiver);
  return ts.isExpressionStatement(call.parent) ? taken : goesTo([call, ...(taken?.values ?? [])]);
}

function closureStep(value: Node, call: Call, seen: Seen): Step {
  const receiver = receiverOf(call);
  if (receiver !== undefined && seen.has(receiver)) {
    return ENDS;
  }
  if (runsAtOnce(value, call)) {
    return isInline(value) ? ENDS : goesTo([call]);
  }
  return takesIn(call) || isKeptOrDropped(call) ? LEAVES : takenStep(call);
}

function givenStep(value: Node, call: Call, seen: Seen): Step {
  if (isClosure(value)) {
    return closureStep(value, call, seen);
  }
  return takesIn(call) ? LEAVES : takenStep(call);
}

function callStep(value: Node, call: Call, seen: Seen): Step {
  if (call.expression !== value) {
    return givenStep(value, call, seen);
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

function keptStep(value: Node, seen: Seen): Step {
  const { parent } = value;
  if (ts.isVariableDeclaration(parent) || ts.isParameter(parent)) {
    return namedStep(parent.name, value);
  }
  if (ts.isPropertyDeclaration(parent)) {
    return isStatic(parent) ? LEAVES : heldBy(parent.parent);
  }
  return isCall(parent) ? callStep(value, parent, seen) : operandStep(value, parent);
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
  const name = nameOfMaker(fn);
  const uses = name === undefined ? undefined : usesOf(name, fn);
  return uses && goesTo(uses.map(creationBy).filter((call) => call !== undefined));
}

function returnedStep(value: Node, seen: Seen): Step {
  const fn = functionAround(value);
  if (fn === undefined) {
    return LEAVES;
  }
  const isCallback = isCall(fn.parent) && runsAtOnce(fn, fn.parent);
  return isCallback || seen.has(fn) ? resultsOf(fn) : heldBy(fn);
}

function stepFrom(value: Node, seen: Seen): Step {
  if (ts.isFunctionLike(value) && !isInline(value)) {
    return functionStep(value);
  }
  if (isReturned(value)) {
    return returnedStep(value, seen);
  }
  return ENDING.has(value.parent.kind) ? ENDS : keptStep(value, seen);
}

export function holdersOf(creation: Node): Node[] | undefined {
  const values = new Set([creation]);
  const holders: Node[] = [];
  for (const value of values) {
    const next = value !== creation && endsWhenDone(value) ? ENDS : stepFrom(value, values);
    if (next === undefined) {
      return undefined;
    }
    for (const holder of next.holders) {
      holders.push(holder);
    }
    for (const each of next.values) {
      values.add(each);
    }
  }
  return holders;
}
