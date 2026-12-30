import { normalizeScanned } from './scanned.mts';

export function normalizeSource({
  text,
  syntax,
}: {
  readonly text: string;
  readonly syntax: string;
}): string {
  switch (syntax) {
    case 'python':
    case 'kotlin':
    case 'java':
    case 'go':
      return normalizeScanned(text, syntax);
    default:
      throw new TypeError(`Unknown syntax ${syntax}`);
  }
}
