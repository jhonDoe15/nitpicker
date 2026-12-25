import type TypeScript from 'typescript';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { descendantsOf, ts, untypedExpression } from '../../typed/typescript-views.mts';
import { syntaxChildren } from '../../../../syntax/children.mts';
import { functionNamed, MAX_DEPTH } from './hook-resolution.mts';

export type Want = string | number | undefined;
export type Kind = 'object' | 'array' | 'function';
type Source = TypeScript.SourceFile;
type Scope = {
  readonly source: Source;
  readonly constants: readonly TypeScript.VariableDeclaration[];
  readonly bindings: ReadonlyMap<string, number>;
  readonly depth: number;
};
type Question = {
  readonly scope: Scope;
  readonly expression: TypeScript.Expression;
  readonly want: Want;
};
type Answer = { readonly kind: Kind | undefined };
type Step = Question | Answer;

export const HOOK_NAME = /^use[A-Z]/u;
const UNKNOWN: readonly Answer[] = [{ kind: undefined }];

function isBinding(node: TypeScript.Node) {
  return (
    ts.isParameter(node) ||
    ts.isVariableDeclaration(node) ||
    ts.isBindingElement(node) ||
    ts.isFunctionDeclaration(node) ||
    ts.isFunctionExpression(node) ||
    ts.isClassDeclaration(node) ||
    ts.isClassExpression(node)
  );
}

function bindingsOf(
  { parameters }: TypeScript.FunctionLikeDeclaration,
  body: TypeScript.ConciseBody,
): Map<string, number> {
  const names = [...parameters, ...syntaxChildren(body)]
    .flatMap(descendantsOf)
    .filter(isBinding)
    .map(({ name }) => name)
    .filter((name) => name !== undefined)
    .filter(ts.isIdentifier);
  const counts = new Map<string, number>();
  for (const { text } of names) {
    counts.set(text, (counts.get(text) ?? 0) + 1);
  }
  return counts;
}

function returnsOf(body: TypeScript.Block): TypeScript.ReturnStatement[] {
  const nodes = depthFirst<TypeScript.Node>(body, (node) =>
    ts.isFunctionLike(node) || ts.isClassLike(node) ? [] : syntaxChildren(node),
  );
  return [...nodes].filter(ts.isReturnStatement);
}

function ownConstants(body: TypeScript.Block): TypeScript.VariableDeclaration[] {
  return body.statements
    .filter(ts.isVariableStatement)
    .filter((each) => (each.declarationList.flags & ts.NodeFlags.Const) !== 0)
    .flatMap((each) => [...each.declarationList.declarations]);
}

function endsByLeaving(body: TypeScript.Block): boolean {
  const last = body.statements.at(-1);
  return last !== undefined && (ts.isReturnStatement(last) || ts.isThrowStatement(last));
}

function returnedValues(scope: Scope, body: TypeScript.Block, want: Want): readonly Step[] {
  const returns = endsByLeaving(body) ? returnsOf(body) : [];
  return returns.length === 0
    ? UNKNOWN
    : returns.flatMap(({ expression }): readonly Step[] =>
        expression === undefined ? UNKNOWN : [{ scope, expression, want }],
      );
}

function hookResult(
  place: { readonly source: Source; readonly depth: number },
  hook: string,
  want: Want,
): readonly Step[] {
  const found = functionNamed(place.source, hook, place.depth);
  const callable = found?.callable;
  const depth = place.depth + 1;
  if (found === undefined || callable?.body === undefined || depth > MAX_DEPTH) {
    return UNKNOWN;
  }
  const { source } = found;
  const { body } = callable;
  const bindings = bindingsOf(callable, body);
  return ts.isBlock(body)
    ? returnedValues({ source, constants: ownConstants(body), bindings, depth }, body, want)
    : [{ scope: { source, constants: [], bindings, depth }, expression: body, want }];
}

function propertySteps(
  scope: Scope,
  object: TypeScript.ObjectLiteralExpression,
  key: string,
): readonly Step[] {
  const deciding = object.properties
    .toReversed()
    .find(
      (each) =>
        ts.isSpreadAssignment(each) ||
        ts.isComputedPropertyName(each.name) ||
        each.name.text === key,
    );
  if (deciding === undefined || (deciding.name && ts.isComputedPropertyName(deciding.name))) {
    return UNKNOWN;
  }
  if (ts.isMethodDeclaration(deciding)) {
    return [{ kind: 'function' }];
  }
  if (ts.isShorthandPropertyAssignment(deciding)) {
    return [{ scope, expression: deciding.name, want: undefined }];
  }
  return ts.isPropertyAssignment(deciding)
    ? [{ scope, expression: deciding.initializer, want: undefined }]
    : UNKNOWN;
}

function elementSteps(
  scope: Scope,
  array: TypeScript.ArrayLiteralExpression,
  index: number,
): readonly Step[] {
  const before = array.elements.slice(0, index + 1);
  const element = before[index];
  return element === undefined || before.some(ts.isSpreadElement)
    ? UNKNOWN
    : [{ scope, expression: element, want: undefined }];
}

function wholeValue(kind: Kind, want: Want): readonly Answer[] {
  return want === undefined ? [{ kind }] : UNKNOWN;
}

function literalSteps(
  scope: Scope,
  node: TypeScript.Expression,
  want: Want,
): readonly Step[] | undefined {
  if (ts.isObjectLiteralExpression(node)) {
    return typeof want === 'string' ? propertySteps(scope, node, want) : wholeValue('object', want);
  }
  if (ts.isArrayLiteralExpression(node)) {
    return typeof want === 'number' ? elementSteps(scope, node, want) : wholeValue('array', want);
  }
  return ts.isArrowFunction(node) || ts.isFunctionExpression(node)
    ? wholeValue('function', want)
    : undefined;
}

function constantSteps(scope: Scope, name: string, want: Want): readonly Step[] {
  const declaration = scope.constants.find(
    (each) => ts.isIdentifier(each.name) && each.name.text === name,
  );
  const expression = scope.bindings.get(name) === 1 ? declaration?.initializer : undefined;
  return expression === undefined ? UNKNOWN : [{ scope, expression, want }];
}

function calledHookSteps(scope: Scope, node: TypeScript.Expression, want: Want): readonly Step[] {
  const callee = ts.isCallExpression(node) ? untypedExpression(node.expression) : undefined;
  return callee !== undefined && ts.isIdentifier(callee) && !scope.bindings.has(callee.text)
    ? hookResult(scope, callee.text, want)
    : UNKNOWN;
}

function questionSteps({ scope, expression, want }: Question): readonly Step[] {
  if (scope.depth > MAX_DEPTH) {
    return UNKNOWN;
  }
  const node = untypedExpression(expression);
  const deeper = { ...scope, depth: scope.depth + 1 };
  const literal = literalSteps(deeper, node, want);
  if (literal !== undefined) {
    return literal;
  }
  if (ts.isIdentifier(node)) {
    return constantSteps(deeper, node.text, want);
  }
  if (ts.isConditionalExpression(node)) {
    return [node.whenTrue, node.whenFalse].map((branch) => ({
      scope: deeper,
      expression: branch,
      want,
    }));
  }
  return calledHookSteps(deeper, node, want);
}

function agreedKind(first: Step): Kind | undefined {
  const kinds: Kind[] = [];
  const steps = depthFirst(first, (step) => ('kind' in step ? [] : questionSteps(step)));
  for (const step of steps) {
    if (!('kind' in step)) {
      continue;
    }
    if (step.kind === undefined) {
      return undefined;
    }
    kinds.push(step.kind);
  }
  return kinds[0];
}

export function freshHookValue(source: Source, hook: string, want: Want): Kind | undefined {
  const results = hookResult({ source, depth: 0 }, hook, want);
  const kinds = results.map(agreedKind);
  return kinds.includes(undefined) ? undefined : kinds[0];
}
