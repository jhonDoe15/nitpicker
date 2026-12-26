import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';

const ts = typescriptApi();

export function isControlNode(node: TypeScript.Node): boolean {
  return (
    ts.isIfStatement(node) ||
    ts.isForStatement(node) ||
    ts.isForInStatement(node) ||
    ts.isForOfStatement(node) ||
    ts.isWhileStatement(node) ||
    ts.isDoStatement(node) ||
    ts.isSwitchStatement(node) ||
    ts.isCatchClause(node)
  );
}

export function isElseIf(node: TypeScript.Node, parent: TypeScript.Node): boolean {
  return ts.isIfStatement(node) && ts.isIfStatement(parent) && parent.elseStatement === node;
}

export function headerParts(node: TypeScript.Node): readonly (TypeScript.Node | undefined)[] {
  if (ts.isForStatement(node)) {
    return [node.initializer, node.condition, node.incrementor];
  }
  if (ts.isForOfStatement(node) || ts.isForInStatement(node)) {
    return [node.initializer, node.expression];
  }
  const tested =
    ts.isIfStatement(node) ||
    ts.isWhileStatement(node) ||
    ts.isDoStatement(node) ||
    ts.isSwitchStatement(node);
  return tested ? [node.expression] : [];
}
