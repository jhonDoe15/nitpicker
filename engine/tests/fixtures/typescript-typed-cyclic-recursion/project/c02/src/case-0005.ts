import type { Type, Node, TypeChecker } from 'typescript';
export function f(type: Type): boolean { for (const part of type.types ?? []) { if (f(part)) return true; } return false; }
