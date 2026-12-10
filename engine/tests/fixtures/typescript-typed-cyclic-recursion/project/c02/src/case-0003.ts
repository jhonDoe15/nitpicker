import type { Type, Node, TypeChecker } from 'typescript';
export function f(type: Type, depth = 0): boolean { return depth < 5 && (type.types ?? []).some((t) => f(t, depth + 1)); }
