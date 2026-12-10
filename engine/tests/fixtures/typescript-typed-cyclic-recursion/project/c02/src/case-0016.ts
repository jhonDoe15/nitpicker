import type { Type, Node, TypeChecker } from 'typescript';
export function f(type: Type, checker: TypeChecker): boolean { const args = checker.getTypeArguments(type); return args.some((a) => f(a, checker)); }
