import type TypeScript from 'typescript';
import { ts } from '../typed/typescript-views.mts';
import { containerApiOf, isLookupMemberName, type ContainerApi } from './container-apis.mts';

type NameNode = TypeScript.MemberName | TypeScript.StringLiteralLike;
type PatternSource = { readonly pattern: TypeScript.Node; readonly key: TypeScript.Node };

export function memberNameNode(expression: TypeScript.Node): NameNode | undefined {
  if (ts.isPropertyAccessExpression(expression)) {
    return expression.name;
  }
  if (
    ts.isElementAccessExpression(expression) &&
    ts.isStringLiteralLike(expression.argumentExpression)
  ) {
    return expression.argumentExpression;
  }
  return undefined;
}

function isAssignmentProperty(
  element: TypeScript.Node,
): element is TypeScript.ShorthandPropertyAssignment | TypeScript.PropertyAssignment {
  return ts.isShorthandPropertyAssignment(element) || ts.isPropertyAssignment(element);
}

function assignedPattern(element: TypeScript.Node): PatternSource | undefined {
  if (!(isAssignmentProperty(element) && ts.isObjectLiteralExpression(element.parent))) {
    return undefined;
  }
  const assignment = element.parent.parent;
  return ts.isBinaryExpression(assignment) &&
    assignment.left === element.parent &&
    assignment.operatorToken.kind === ts.SyntaxKind.EqualsToken
    ? { pattern: assignment.right, key: element.name }
    : undefined;
}

function patternSource(element: TypeScript.Node): PatternSource | undefined {
  if (ts.isBindingElement(element) && ts.isObjectBindingPattern(element.parent)) {
    return { pattern: element.parent, key: element.propertyName ?? element.name };
  }
  return assignedPattern(element);
}

function destructuredLookup(
  element: TypeScript.Node,
  checker: TypeScript.TypeChecker,
): ContainerApi | undefined {
  const source = patternSource(element);
  const name = source?.key;
  if (
    source === undefined ||
    name === undefined ||
    !(ts.isIdentifier(name) || ts.isStringLiteralLike(name)) ||
    !isLookupMemberName(name.text)
  ) {
    return undefined;
  }
  return containerApiOf(checker.getTypeAtLocation(source.pattern).getProperty(name.text));
}

export function directLookup(
  node: TypeScript.Node,
  checker: TypeScript.TypeChecker,
): ContainerApi | undefined {
  const name = memberNameNode(node);
  if (name !== undefined) {
    return isLookupMemberName(name.text)
      ? containerApiOf(checker.getSymbolAtLocation(name))
      : undefined;
  }
  return destructuredLookup(node, checker);
}
