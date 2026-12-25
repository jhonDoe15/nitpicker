import type TypeScript from 'typescript';
import { ts } from '../../../../../../typed/typescript-views.mts';
import {
  isCall,
  isInline,
  isKeptOrDropped,
  keeps,
  keepsResult,
  runsAtOnce,
  starts,
  takesIn,
  type Call,
} from '../calls.mts';
import { creationBy } from '../creation-sites.mts';
import { isClosure, isNew } from '../local-names.mts';
import { argumentFor, nameInside } from './options.mts';
import {
  ENDS,
  goesTo,
  localStep,
  namedStep,
  usesOfNames,
  type Next,
  type Step,
  type Walk,
} from './steps.mts';

type Node = TypeScript.Node;

function receiverOf({ expression, arguments: given }: Call): Node | undefined {
  if (ts.isPropertyAccessExpression(expression) && expression.name.text === 'assign') {
    return given?.[0];
  }
  return ts.isPropertyAccessExpression(expression) ? expression.expression : undefined;
}

function calledFunction(call: Call, checker: TypeScript.TypeChecker) {
  return ts.isIdentifier(call.expression)
    ? checker.getResolvedSignature(call)?.declaration
    : undefined;
}

function parameterFor(
  argument: Node,
  call: Call,
  checker: TypeScript.TypeChecker,
): TypeScript.ParameterDeclaration | undefined {
  const fn = calledFunction(call, checker);
  const parameter = fn?.parameters.find((_, index) => call.arguments?.[index] === argument);
  return fn !== undefined &&
    parameter !== undefined &&
    ts.isParameter(parameter) &&
    parameter.dotDotDotToken === undefined &&
    'body' in fn &&
    fn.body !== undefined
    ? parameter
    : undefined;
}

function insideStep(value: Node, call: Call, { entered, checker }: Walk): Step {
  const parameter = parameterFor(argumentFor(value), call, checker);
  if (parameter === undefined) {
    return 'unknown';
  }
  entered.add(parameter.parent);
  return namedStep(nameInside(value, parameter), parameter);
}

function guessedStep(taken: Next, inside: Step): Step {
  if (inside === 'kept') {
    return 'kept';
  }
  return inside === 'unknown' ? taken : goesTo(taken.values, inside.values);
}

function takenStep(call: Call): Step {
  const receiver = receiverOf(call);
  const taken = receiver === undefined ? 'unknown' : localStep(receiver);
  const isDropped = ts.isExpressionStatement(call.parent);
  if (typeof taken !== 'string') {
    return isDropped ? taken : goesTo([call, ...taken.values]);
  }
  if (keeps(call) && !isNew(receiver)) {
    return taken;
  }
  return isDropped ? 'unknown' : goesTo([call]);
}

function handedStep(value: Node, call: Call, walk: Walk): Step {
  const inside = insideStep(value, call, walk);
  if (inside !== 'unknown') {
    return inside === 'kept' ? inside : goesTo([call, ...inside.values]);
  }
  const isHandler = isClosure(value) && receiverOf(call) !== undefined;
  return isHandler && ts.isExpressionStatement(call.parent) ? 'kept' : 'unknown';
}

function isRunHere(value: Node, call: Call, { seen }: Walk): boolean {
  const receiver = receiverOf(call);
  return receiver !== undefined && isClosure(value) && seen.has(receiver);
}

function takenInStep(value: Node, call: Call, walk: Walk): Step {
  const inside = insideStep(value, call, walk);
  return inside === 'unknown' ? 'kept' : guessedStep(goesTo([call]), inside);
}

function passedStep(value: Node, call: Call, walk: Walk): Step {
  const taken = isClosure(value) && isKeptOrDropped(call) ? 'unknown' : takenStep(call);
  if (taken === 'kept') {
    return taken;
  }
  return taken === 'unknown'
    ? handedStep(value, call, walk)
    : guessedStep(taken, insideStep(value, call, walk));
}

export function givenStep(value: Node, call: Call, walk: Walk): Step {
  if (isRunHere(value, call, walk)) {
    return ENDS;
  }
  if (runsAtOnce(value, call)) {
    return isInline(value) ? ENDS : goesTo([call]);
  }
  if (starts(call)) {
    return 'kept';
  }
  return takesIn(call) ? takenInStep(value, call, walk) : passedStep(value, call, walk);
}

export function callbackStep(callback: Node, call: Call, { entered, checker }: Walk): Step {
  if (keepsResult(call)) {
    return 'unknown';
  }
  const parameter = parameterFor(callback, call, checker);
  if (parameter === undefined) {
    return goesTo([call]);
  }
  entered.add(parameter.parent);
  const uses = usesOfNames(parameter.name, parameter);
  const results = uses?.map(creationBy).filter((result) => result !== undefined);
  return results === undefined ? 'kept' : goesTo([call], results);
}
