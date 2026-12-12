import type { Type, Node, TypeChecker } from 'typescript';
import type * as ts from "typescript";
export function f(type: ts.Type): boolean { return (type.types ?? []).some((t) => f(t)); }
