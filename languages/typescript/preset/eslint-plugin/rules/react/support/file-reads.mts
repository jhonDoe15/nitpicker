import { readFileSync } from 'node:fs';
import { decodedText } from '../../../../../../../shared/source-text/encoding/marked-text.mts';

type ReadOutcome =
  { readonly kind: 'read'; readonly text: string } | { readonly kind: 'unreadable' };
type ParseOutcome =
  { readonly kind: 'parsed'; readonly value: unknown } | { readonly kind: 'malformed-json' };

export function readTextFile(file: string): ReadOutcome {
  try {
    return { kind: 'read', text: decodedText(readFileSync(file)) };
  } catch {
    return { kind: 'unreadable' };
  }
}

export function parseJson(text: string): ParseOutcome {
  try {
    const value: unknown = JSON.parse(text);
    return { kind: 'parsed', value };
  } catch {
    return { kind: 'malformed-json' };
  }
}
