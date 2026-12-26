import { readFileSync } from 'node:fs';
import { SUPPRESS_WARNINGS } from '../../javac/lint-staging.mts';

const LATIN1 = 'latin1';
const STRING_LITERAL = /"((?:[^"\\]|\\.)*)"/gu;
const PLAIN_VALUE = /^[\s,{}=]*(?:value[\s,{}=]*)?$/u;

function namesCategory(annotation: string, categories: ReadonlySet<string>): boolean {
  const literals = [...annotation.matchAll(STRING_LITERAL)].map(([, text = '']) => text);
  const rest = annotation
    .replace(/^[^(]*\(/u, '')
    .replace(/\)$/u, '')
    .replaceAll(STRING_LITERAL, '');
  return (
    literals.some((text) => categories.has(text) || text.includes('\\')) || !PLAIN_VALUE.test(rest)
  );
}

export function suppressesLint(file: string, categories: ReadonlySet<string>): boolean {
  const text = readFileSync(file, LATIN1);
  return [...text.matchAll(SUPPRESS_WARNINGS)].some(([annotation]) =>
    namesCategory(annotation, categories),
  );
}
