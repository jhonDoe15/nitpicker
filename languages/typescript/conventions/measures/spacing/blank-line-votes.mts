import { fieldOf } from '../../../../../shared/values/readers.mts';
import { parsedSource } from '../typescript-syntax.mts';
import { spacingVotes } from './syntax-votes.mts';
import { DECLARATION_FILE } from '../../../../../shared/patterns/file-patterns.mts';

const MIN_SITES = 3;
const PADDED_SHARE = 0.9;

function hasSyntaxErrors(source: object): boolean {
  const diagnostics = fieldOf(source, 'parseDiagnostics');
  return !Array.isArray(diagnostics) || diagnostics.length > 0;
}

export function blankLineVotes(text: string, file: string): string[] {
  if (DECLARATION_FILE.test(file)) {
    return [];
  }
  const { ts, source } = parsedSource(text, file);
  if (hasSyntaxErrors(source)) {
    return [];
  }
  const sites = spacingVotes(ts, source, text.split(/\r?\n/u));
  if (sites.length < MIN_SITES) {
    return [];
  }
  const padded = sites.filter(({ blank }) => blank).length;
  return [padded >= sites.length * PADDED_SHARE ? 'padded' : 'compact'];
}
