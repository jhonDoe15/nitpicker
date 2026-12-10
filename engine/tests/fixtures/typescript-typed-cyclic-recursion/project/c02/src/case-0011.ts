import type { Type, Node, TypeChecker } from 'typescript';
export function f(type?: Type): boolean { return type?.base ? f(type.base) : false; }
