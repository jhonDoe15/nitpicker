import { accessSync, constants, existsSync, lstatSync, mkdirSync } from 'node:fs';
import { tmpdir, userInfo } from 'node:os';
import path from 'node:path';
import { insideFolder } from '../../../shared/paths/contained-path.mts';
import { attempt } from '../../../shared/values/attempt/attempt.mts';

const OWNER_ONLY = 0o700;
const OTHERS_MAY_WRITE = 0o022;
const WINDOWS_UID = -1;

function userId(): number {
  return process.getuid?.() ?? WINDOWS_UID;
}

function userLabel(): string {
  const uid = userId();
  return uid === WINDOWS_UID ? userInfo().username : String(uid);
}

function canHoldFiles(folder: string, mode?: number): boolean {
  return attempt(() => {
    mkdirSync(folder, { recursive: true, ...(mode === undefined ? {} : { mode }) });
    accessSync(folder, constants.W_OK);
  }).ok;
}

export function isPrivateFolder(folder: string): boolean {
  const stats = lstatSync(folder, { throwIfNoEntry: false });
  if (stats?.isDirectory() !== true) {
    return false;
  }
  return (
    userId() === WINDOWS_UID || (stats.uid === userId() && (stats.mode & OTHERS_MAY_WRITE) === 0)
  );
}

export function temporaryCacheFolder(temporary: string = tmpdir()): string {
  return path.join(temporary, `nitpicker-cache-${userLabel()}`);
}

export function writableFolder(
  preferred: string,
  {
    fallback = temporaryCacheFolder(),
    mode,
  }: { readonly fallback?: string; readonly mode?: number } = {},
): string | undefined {
  if (canHoldFiles(preferred, mode)) {
    return preferred;
  }
  return canHoldFiles(fallback, OWNER_ONLY) && isPrivateFolder(fallback) ? fallback : undefined;
}

export function privateCacheFolder(preferred: string, entry?: string): string | undefined {
  const held = entry === undefined ? undefined : insideFolder(preferred, entry, 'cache entry');
  if (held !== undefined && existsSync(held)) {
    return preferred;
  }
  return writableFolder(preferred, { mode: OWNER_ONLY });
}
