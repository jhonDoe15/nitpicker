import type { Type, Node, TypeChecker } from 'typescript';
export function f(node: Node): number { return node.parent ? f(node.parent) : 0; }
