import type TypeScript from 'typescript';
import type { EslintMessage } from '../typed/engine.mts';
import { findReportedNode } from '../syntax.mts';
import { reportedPositions } from '../messages/message-positions.mts';
import { chainOf, parentOf, typescriptApi } from '../../typed/typescript-program.mts';

type Node = TypeScript.Node;

const ts = typescriptApi();

export type Report = {
  readonly ruleId: string;
  readonly text: string;
  readonly node: Node;
  readonly position: number;
  readonly sourceFile: TypeScript.SourceFile;
  readonly relativePath: string;
  readonly absolutePath: string;
};

export type ReportedFile = { readonly relativePath: string; readonly canonicalPath: string };

export function reportOf(
  message: EslintMessage,
  sourceFile: TypeScript.SourceFile,
  file: ReportedFile,
): Report | undefined {
  if (typeof message.ruleId !== 'string' || typeof message.message !== 'string') {
    return undefined;
  }
  if (typeof message.line !== 'number' || typeof message.column !== 'number') {
    return undefined;
  }
  const positions = reportedPositions(message, 'report', sourceFile);
  return {
    ruleId: message.ruleId,
    text: message.message,
    node: findReportedNode(sourceFile, positions.sourcePosition, positions.endPosition),
    position: positions.sourcePosition,
    sourceFile,
    relativePath: file.relativePath,
    absolutePath: file.canonicalPath,
  };
}

export function ancestorsOf(node: Node): Node[] {
  return chainOf(parentOf(node), parentOf);
}

export function isFunctionNode(node: Node): node is TypeScript.FunctionLikeDeclaration {
  return ts.isArrowFunction(node) || ts.isFunctionExpression(node);
}

export function enclosingFunction(node: Node): TypeScript.FunctionLikeDeclaration | undefined {
  for (const ancestor of ancestorsOf(node)) {
    if (
      isFunctionNode(ancestor) ||
      ts.isFunctionDeclaration(ancestor) ||
      ts.isMethodDeclaration(ancestor)
    ) {
      return ancestor;
    }
  }
  return undefined;
}

export function unwrapped(node: Node): Node {
  const layers = [node];
  for (const current of layers) {
    if (!(
      ts.isParenthesizedExpression(current) ||
      ts.isAsExpression(current) ||
      ts.isNonNullExpression(current) ||
      ts.isSatisfiesExpression(current) ||
      ts.isTypeAssertionExpression(current)
    )) {
      return current;
    }
    layers.push(current.expression);
  }
  return node;
}

export function calleeName(call: TypeScript.CallExpression): string | undefined {
  return dottedName(call.expression);
}

export function dottedName(node: Node): string | undefined {
  const names: string[] = [];
  const pending = [node];
  for (const current of pending) {
    const inner = unwrapped(current);
    if (ts.isIdentifier(inner)) {
      return [inner.text, ...names.reverse()].join('.');
    }
    if (!ts.isPropertyAccessExpression(inner)) {
      return undefined;
    }
    names.push(inner.name.text);
    pending.push(inner.expression);
  }
  return undefined;
}

export function callTaking(node: Node): TypeScript.CallExpression | undefined {
  const parent = parentOf(node);
  if (parent === undefined || !ts.isCallExpression(parent)) {
    return undefined;
  }
  return parent.arguments.some((argument) => argument === node) ? parent : undefined;
}

export function enclosingCall(node: Node): TypeScript.CallExpression | undefined {
  for (const candidate of [node, ...ancestorsOf(node)]) {
    if (ts.isCallExpression(candidate)) {
      return candidate;
    }
  }
  return undefined;
}

function commentRangesAround(text: string, node: Node): TypeScript.CommentRange[] {
  return [
    ...(ts.getLeadingCommentRanges(text, node.pos) ?? []),
    ...(ts.getTrailingCommentRanges(text, node.end) ?? []),
  ];
}

export function commentTexts(sourceFile: TypeScript.SourceFile, node: Node): string[] {
  const { text } = sourceFile;
  const start = node.getStart(sourceFile);
  const seen = new Map<number, string>();
  const pending = [node];
  for (const current of pending) {
    const inside = commentRangesAround(text, current).filter(
      (range) => range.pos >= start && range.end <= node.end,
    );
    for (const range of inside) {
      seen.set(range.pos, text.slice(range.pos, range.end));
    }
    for (const child of current.getChildren(sourceFile)) {
      pending.push(child);
    }
  }
  return [...seen.values()];
}
