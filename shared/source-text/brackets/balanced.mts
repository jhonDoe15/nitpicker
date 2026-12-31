import { balancedAt } from './matching-close.mts';

export const PARENTHESES: readonly string[] = ['(', ')'];
export const BRACES: readonly string[] = ['{', '}'];

export function depthChange(
  character: string,
  left: string | undefined,
  right: string | undefined,
): number {
  if (character === left) {
    return 1;
  }
  return character === right ? -1 : 0;
}

export function balancedEnd(text: string, open: number, brackets: readonly string[]): number {
  if (!brackets.includes(text.charAt(open))) {
    return Math.min(open, text.length);
  }
  const end = balancedAt(text, open, brackets.join(''));
  return end === -1 ? text.length : end;
}
