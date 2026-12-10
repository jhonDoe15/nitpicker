import type { Type, Node, TypeChecker } from 'typescript';
export function f(type: Type): boolean { return (type.types ?? []).some((t) => f(t)); }
