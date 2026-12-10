import type { Type, Node, TypeChecker } from 'typescript';
export function f(type: Type, checker: TypeChecker): boolean { return checker.getTypeArguments(type).some((a) => f(a, checker)); }
