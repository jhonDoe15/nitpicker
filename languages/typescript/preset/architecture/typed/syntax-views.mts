import type TypeScript from 'typescript';
import { listOf } from '../../../../../shared/values/readers.mts';
import { depthFirst as walk } from '../../../../../shared/traversal.mts';

export function depthFirst<T>(root: T, children: (node: T) => readonly T[]): T[] {
  return [...walk(root, children)];
}

export function parseDiagnosticsOf(file: TypeScript.SourceFile): readonly TypeScript.Diagnostic[] {
  return 'parseDiagnostics' in file && Array.isArray(file.parseDiagnostics)
    ? listOf(file.parseDiagnostics).filter(isDiagnostic)
    : [];
}

function isDiagnostic(value: unknown): value is TypeScript.Diagnostic {
  return typeof value === 'object' && value !== null && 'messageText' in value;
}

export function isNode(value: unknown): value is TypeScript.Node {
  return typeof value === 'object' && value !== null && 'kind' in value;
}
