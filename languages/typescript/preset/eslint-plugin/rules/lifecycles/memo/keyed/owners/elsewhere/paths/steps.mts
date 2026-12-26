import type TypeScript from 'typescript';
import { ts } from '../../../../../../typed/typescript-views.mts';
import { boundNames, isMadeHere, isOuter, usesOf } from '../local-names.mts';

type Node = TypeScript.Node;
export type Next = {
  readonly values: readonly Node[];
  readonly holders: readonly Node[];
  readonly guesses: readonly Node[];
};
export const UNTOLD = 'unknown';
export type Step = Next | 'kept' | typeof UNTOLD;
export type Walk = {
  readonly seen: Set<Node>;
  readonly guessed: Set<Node>;
  readonly entered: ReadonlySet<Node>;
  readonly enter: (fn: Node) => void;
  readonly checker: TypeScript.TypeChecker;
};

export const ENDS: Next = { values: [], holders: [], guesses: [] };
export const PASSING_OPERATORS: ReadonlySet<TypeScript.SyntaxKind> = new Set([
  ts.SyntaxKind.AmpersandAmpersandToken,
  ts.SyntaxKind.BarBarToken,
  ts.SyntaxKind.CommaToken,
  ts.SyntaxKind.QuestionQuestionToken,
]);
export const PASSING: ReadonlySet<TypeScript.SyntaxKind> = new Set([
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
export const ENDING: ReadonlySet<TypeScript.SyntaxKind> = new Set([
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

export function goesTo(values: readonly Node[], guesses: readonly Node[] = []): Next {
  return { values, holders: [], guesses };
}

export function heldBy(holder: Node | undefined): Step {
  return holder === undefined ? UNTOLD : { values: [], holders: [holder], guesses: [] };
}

export function usesOfNames(name: TypeScript.BindingName, near: Node): Node[] | undefined {
  const names = boundNames(name);
  const found = names.map((each) => usesOf(each, near)).filter((uses) => uses !== undefined);
  return found.length < names.length ? undefined : found.flat();
}

export function namedStep(name: TypeScript.BindingName, near: Node): Step {
  const uses = usesOfNames(name, near);
  return uses === undefined ? 'kept' : goesTo(uses);
}

export function localStep(object: Node): Step {
  if (ts.isIdentifier(object) && isMadeHere(object)) {
    return namedStep(object, object);
  }
  return isOuter(object) ? 'kept' : UNTOLD;
}
