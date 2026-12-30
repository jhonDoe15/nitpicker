import { closeSync, openSync, writeFileSync } from 'node:fs';
import { writePieces } from './json-pieces.mts';

/** Writes a file piece by piece, for contents that are too large to join first. */
export function writePiecesFile(file: string, pieces: Iterable<string>): void {
  const descriptor = openSync(file, 'w');
  try {
    writePieces(pieces, (text) => {
      writeFileSync(descriptor, text);
    });
  } finally {
    closeSync(descriptor);
  }
}
