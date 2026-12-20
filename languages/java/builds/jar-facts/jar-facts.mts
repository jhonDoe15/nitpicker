import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { centralDirectory } from '../../../../shared/archives/zip-entries.mts';
import { jarKey, storeDigest, storedDigest, storeScan, storedScan } from './jar-store.mts';
import { scanJar, type JarRead, type ZipOpener } from './jar-scan.mts';

export { scanOrThrow, type JarRead, type JarScan, type ProbedName } from './jar-scan.mts';

const DIGEST = 'sha256';

export type JarFactsOptions = {
  readonly directory?: () => string | undefined;
  readonly open?: ZipOpener;
};

export type JarFacts = {
  scanOf(file: string): JarRead;
  digestOf(file: string): string;
};

function sharedDirectory(): string | undefined {
  const directory = process.env[SHARED_BUILD_DIRECTORY_ENVIRONMENT];
  return directory === undefined || directory.length === 0 ? undefined : directory;
}

function computedDigest(file: string): string {
  const directory = centralDirectory(file);
  return directory.kind === 'directory'
    ? createHash(DIGEST)
        .update(`zip ${String(statSync(file).size)}\0`)
        .update(directory.bytes)
        .digest('hex')
    : createHash(DIGEST).update(readFileSync(file)).digest('hex');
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
  return {
    scanOf(file) {
      const key = jarKey(file);
      const remembered = key === undefined ? undefined : scans.get(key);
      if (key === undefined || remembered !== undefined) {
        return remembered ?? scanJar(file, open);
      }
      const shared = directory();
      const stored = shared === undefined ? undefined : storedScan(shared, key);
      const read: JarRead =
        stored === undefined ? scanJar(file, open) : { kind: 'scan', scan: stored };
      if (read.kind === 'scan') {
        scans.set(key, read);
        if (shared !== undefined && stored === undefined) {
          storeScan(shared, key, read.scan);
        }
      }
      return read;
    },
    digestOf(file) {
      const key = jarKey(file);
      const remembered = key === undefined ? undefined : digests.get(key);
      if (key === undefined || remembered !== undefined) {
        return remembered ?? computedDigest(file);
      }
      const shared = directory();
      const stored = shared === undefined ? undefined : storedDigest(shared, key);
      const digest = stored ?? computedDigest(file);
      digests.set(key, digest);
      if (shared !== undefined && stored === undefined) {
        storeDigest(shared, key, digest);
      }
      return digest;
    },
  };
}

export const jarFacts: JarFacts = createJarFacts();
