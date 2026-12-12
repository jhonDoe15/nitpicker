import type { Type, Node, TypeChecker } from 'typescript';
export function f(type: Type | undefined): boolean { return type?.constraint ? f(type.constraint) : false; }
