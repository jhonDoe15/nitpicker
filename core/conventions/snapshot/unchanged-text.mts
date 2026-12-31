import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { fieldOf } from '../../../shared/values/readers.mts';

type StoredFile = { readonly oid: string; readonly size: number };

const SHA1_LENGTH = 40;

function objectId(bytes: Buffer, idLength: number): string {
  return createHash(idLength === SHA1_LENGTH ? 'sha1' : 'sha256')
    .update(`blob ${String(bytes.length)}\0`)
    .update(bytes)
    .digest('hex');
}

function bytesOf(file: string, size: number): Buffer | undefined {
  try {
    const stats = statSync(file, { throwIfNoEntry: false });
    return stats?.isFile() === true && stats.size === size ? readFileSync(file) : undefined;
  } catch (error) {
    if (fieldOf(error, 'code') !== undefined) {
      return undefined;
    }
    throw error;
  }
}

/** The text of a checked-out file, if its bytes are the ones Git stores under the id. */
export function unchangedText(file: string, { oid, size }: StoredFile): string | undefined {
  const bytes = bytesOf(file, size);
  return bytes !== undefined && objectId(bytes, oid.length) === oid
    ? bytes.toString('utf8')
    : undefined;
}
