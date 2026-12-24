import { readFileSync } from 'node:fs';
import { parseJson } from '../readers.mts';

type JsonRead = { readonly value?: object; readonly error?: unknown };

export function readJson(file: string): JsonRead {
  try {
    const parsed = parseJson(readFileSync(file, 'utf8'));
    return typeof parsed === 'object' && parsed !== null ? { value: parsed } : {};
  } catch (error) {
    return { error };
  }
}
