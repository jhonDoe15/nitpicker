import type { Type, Node, TypeChecker } from 'typescript';
export function f(node: Node): boolean { return (node.types ?? []).some((t) => f(t)); }
