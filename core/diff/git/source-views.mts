import { sourceLanguage } from '../../../shared/source-text/format-tokens.mts';
import { alignSequences } from '../../../shared/source-text/token-alignment.mts';

export type SourceLanguage = { readonly name: string };

export type LineToken = { readonly text: string; readonly line: number };

function isSourceLanguage(value: unknown): value is SourceLanguage {
  return typeof value === 'object' && value !== null && 'name' in value;
}

export function languageOfPath(filePath: string): SourceLanguage | undefined {
  const found = sourceLanguage(filePath);
  return isSourceLanguage(found) ? found : undefined;
}

export function alignedPairs(
  left: readonly LineToken[],
  right: readonly LineToken[],
  maxEdits: number,
): [number, number][] | undefined {
  return alignSequences(left, right, maxEdits);
}
