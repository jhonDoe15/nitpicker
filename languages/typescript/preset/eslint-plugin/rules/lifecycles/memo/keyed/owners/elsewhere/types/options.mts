import type TypeScript from 'typescript';
import { ts } from '../../../../../../typed/typescript-views.mts';
import { isCall } from '../calls.mts';

type Node = TypeScript.Node;

function isOption(value: Node): value is TypeScript.ObjectLiteralElementLike {
  return ts.isPropertyAssignment(value) || ts.isShorthandPropertyAssignment(value);
}

export function argumentFor(value: Node): Node {
  return isOption(value) && isCall(value.parent.parent) ? value.parent : value;
}

export function nameInside(
  value: Node,
  { name }: TypeScript.ParameterDeclaration,
): TypeScript.BindingName {
  if (!(isOption(value) && ts.isObjectBindingPattern(name))) {
    return name;
  }
  const key = value.name?.getText();
  const taken = name.elements.find(
    (each) => (each.propertyName ?? each.name).getText() === key && !each.dotDotDotToken,
  );
  return taken?.name ?? name;
}
