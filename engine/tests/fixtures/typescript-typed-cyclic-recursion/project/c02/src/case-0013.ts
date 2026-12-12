import type { Type, Node, TypeChecker } from 'typescript';
import type { Node as E, Expr } from "estree";
export function f(node: E): boolean { return node.deps.some((t) => f(t)); }
export function g(node: Expr): boolean { return node.deps.some((t) => g(t)); }
