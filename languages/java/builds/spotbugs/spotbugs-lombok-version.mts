import { existsSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { jarFacts } from '../jar-facts/jar-facts.mts';

const MANIFEST = 'META-INF/MANIFEST.MF';
const VERSION_LINE = /^Lombok-Version:\s*(\S+)/mu;
const LOMBOK_COORDINATE = 'org.projectlombok:lombok:';
const FIRST_MARKING: readonly number[] = [1, 18, 34];

type ManifestRead =
  | { readonly kind: 'read'; readonly text: string | undefined }
  | { readonly kind: 'unreadable'; readonly cause: unknown };

function manifestOf(entry: string): ManifestRead {
  try {
    if (!existsSync(entry)) {
      return { kind: 'read', text: undefined };
    }
    if (statSync(entry).isDirectory()) {
      const file = path.join(entry, MANIFEST);
      return { kind: 'read', text: existsSync(file) ? readFileSync(file, 'utf8') : undefined };
    }
    const read = jarFacts.scanOf(entry);
    if (read.kind !== 'scan') {
      return { kind: 'unreadable', cause: read.error };
    }
    return { kind: 'read', text: read.scan.manifest };
  } catch (error) {
    return { kind: 'unreadable', cause: error };
  }
}

function manifestTextOf(entry: string): string {
  const manifest = manifestOf(entry);
  return manifest.kind === 'read' ? (manifest.text ?? '') : '';
}

export function lombokVersionOf(entries: readonly string[]): string | undefined {
  for (const entry of entries) {
    const version = VERSION_LINE.exec(manifestTextOf(entry))?.[1];
    if (version !== undefined) {
      return version;
    }
  }
  return undefined;
}

export function declaredLombokVersion(coordinates: readonly string[]): string | undefined {
  const declared = coordinates.find((coordinate) => coordinate.startsWith(LOMBOK_COORDINATE));
  return declared?.slice(LOMBOK_COORDINATE.length).split(':')[0];
}

export function marksGeneratedByDefault(version: string | undefined): boolean {
  const parts = (version ?? '').split(/[.-]/u).map(Number);
  for (const [at, least] of FIRST_MARKING.entries()) {
    const part = parts[at];
    if (part === undefined || Number.isNaN(part)) {
      return false;
    }
    if (part !== least) {
      return part > least;
    }
  }
  return true;
}
