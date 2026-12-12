import type { Type, Node, TypeChecker } from 'typescript';
export function f(type: Type, seen = new Set<Type>()): boolean { if (seen.has(type)) return false; seen.add(type); return (type.types ?? []).some((t) => f(t, seen)); }
