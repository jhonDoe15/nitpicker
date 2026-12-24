import { readFileSync } from 'node:fs';
import { blankComments } from '../../adapters/review-rules/java-sources.mts';

const HEADER_DECLARATION = /^(?:(?:package|import)\s[\p{L}\p{N}\s_$.*]+)?$/u;

export function declaresNothing(file: string): boolean {
  const text = readFileSync(file, 'utf8');
  if (text.includes(String.raw`\u`)) {
    return false;
  }
  const declarations = blankComments(text.replaceAll(/\r\n?/gu, '\n'))
    .split(';')
    .map((declaration) => declaration.trim());
  return (
    declarations.at(-1) === '' &&
    declarations.every((declaration) => HEADER_DECLARATION.test(declaration))
  );
}
