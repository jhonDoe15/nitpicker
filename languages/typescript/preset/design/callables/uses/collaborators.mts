import type TypeScript from 'typescript';
import { ts, chainEnd } from '../../syntax/typed.mts';
import { declaredTypeOf, isWrapper } from '../../syntax/nodes.mts';
import { entryOfNodeOrType } from '../../types/type-lookup.mts';
import type { Scope } from '../../design-types.mts';

type Node = TypeScript.Node;

const OBJECT_KINDS = new Set(['class', 'interface', 'data']);
const EQUALITY = 'equals';

function asksObject(access: Node): boolean {
  const value = chainEnd(access, (current) =>
    isWrapper(current.parent) ? current.parent : undefined,
  );
  const question = value.parent;
  return (
    ts.isPropertyAccessExpression(question) &&
    question.questionDotToken === undefined &&
    question.name.text !== EQUALITY &&
    ts.isCallExpression(question.parent) &&
    question.parent.expression === question
  );
}

function isReadonly(declaration: Node): boolean {
  return (
    ts.canHaveModifiers(declaration) &&
    (ts.getModifiers(declaration) ?? []).some(({ kind }) => kind === ts.SyntaxKind.ReadonlyKeyword)
  );
}

export function isAskedCollaborator(scope: Scope, access: Node): boolean {
  if (!(ts.isPropertyAccessExpression(access) && asksObject(access))) {
    return false;
  }
  const declaration = scope.checker.getSymbolAtLocation(access.name)?.valueDeclaration;
  if (declaration === undefined || !isReadonly(declaration)) {
    return false;
  }
  const type = scope.checker.getTypeAtLocation(access);
  const entry = entryOfNodeOrType(scope, { typeNode: declaredTypeOf(declaration), type });
  return (
    entry !== undefined &&
    OBJECT_KINDS.has(entry.kind) &&
    scope.checker.getNonNullableType(type).getProperty(EQUALITY) === undefined
  );
}
