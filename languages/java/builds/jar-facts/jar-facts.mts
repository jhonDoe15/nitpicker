import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { centralDirectory } from '../../../../shared/archives/zip-entries.mts';
import {
  jarKey,
  sharedDirectory,
  storeDigest,
  storedDigest,
  storeScan,
  storedScan,
} from './jar-store.mts';
import { scanJar, type JarRead, type ZipOpener } from './jar-scan.mts';

export { factOrThrow, scanOrThrow, type ProbedName } from './jar-scan.mts';

const DIGEST = 'sha256';

export type JarFactsOptions = {
  readonly directory?: () => string | undefined;
  readonly open?: ZipOpener;
};

export type JarFacts = {
  scanOf(file: string): JarRead;
  digestOf(file: string): string;
};

function computedDigest(file: string): string {
  const directory = centralDirectory(file);
  return directory.kind === 'directory'
    ? createHash(DIGEST)
        .update(`zip ${String(statSync(file).size)}\0`)
        .update(directory.bytes)
        .digest('hex')
    : createHash(DIGEST).update(readFileSync(file)).digest('hex');
}

function remembered<Value>(
  cache: ReadonlyMap<string, Value>,
  key: string | undefined,
): Value | undefined {
  return key === undefined ? undefined : cache.get(key);
}

function sharedValue<Value>(
  shared: string | undefined,
  key: string,
  read: (directory: string, key: string) => Value | undefined,
): Value | undefined {
  return shared === undefined ? undefined : read(shared, key);
}

/**
 * The facts the Java steps read from class path jars, kept per jar for the whole build: in this process, and in the
 * build's shared folder for the other processes of the run. A jar is identified by its path, size, modification time,
 * inode and change time, so a rewritten jar is read again.
 */
export function createJarFacts({
  directory = sharedDirectory,
  open,
}: JarFactsOptions = {}): JarFacts {
  const scans = new Map<string, JarRead & { readonly kind: 'scan' }>();
  const digests = new Map<string, string>();
  function keptScan(file: string, key: string): JarRead {
    const shared = directory();
    const stored = sharedValue(shared, key, storedScan);
    const read: JarRead =
      stored === undefined ? scanJar(file, open) : { kind: 'scan', scan: stored };
    if (read.kind === 'scan') {
      scans.set(key, read);
      if (shared !== undefined && stored === undefined) {
        storeScan(shared, key, read.scan);
      }
    }
    return read;
  }
  function keptDigest(file: string, key: string): string {
    const shared = directory();
    const stored = sharedValue(shared, key, storedDigest);
    const digest = stored ?? computedDigest(file);
    digests.set(key, digest);
    if (shared !== undefined && stored === undefined) {
      storeDigest(shared, key, digest);
    }
    return digest;
  }
  return {
    scanOf(file) {
      const key = jarKey(file);
      const known = remembered(scans, key);
      return key === undefined || known !== undefined
        ? (known ?? scanJar(file, open))
        : keptScan(file, key);
    },
    digestOf(file) {
      const key = jarKey(file);
      const known = remembered(digests, key);
      return key === undefined || known !== undefined
        ? (known ?? computedDigest(file))
        : keptDigest(file, key);
    },
  };
}

export const jarFacts: JarFacts = createJarFacts();
