export type Boundary =
  'afterBlock' | 'afterImports' | 'controlFlow' | 'declaration' | 'multilineBinding';

export function hasBlankLine(lines: readonly string[], from: number, to: number): boolean {
  return lines.slice(from, to - 1).some((line) => line.trim() === '');
}
