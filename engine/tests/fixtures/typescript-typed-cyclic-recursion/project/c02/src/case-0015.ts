import type { Type, Node, TypeChecker } from 'typescript';
export function f(type: Type): boolean { const { types } = type; return (types ?? []).some((t) => f(t)); }
