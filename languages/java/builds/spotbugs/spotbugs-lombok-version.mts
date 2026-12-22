import { existsSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { jarFacts } from '../jar-facts/jar-facts.mts';
import { valueOr } from '../../../../shared/values/attempt/attempt.mts';

const MANIFEST = 'META-INF/MANIFEST.MF';
const VERSION_LINE = /^Lombok-Version:\s*(\S+)/mu;
const LOMBOK_COORDINATE = 'org.projectlombok:lombok:';
const FIRST_MARKING: readonly number[] = [1, 18, 34];

function directoryVersion(entry: string): string | undefined {
  const file = path.join(entry, MANIFEST);
  return existsSync(file) ? VERSION_LINE.exec(readFileSync(file, 'utf8'))?.[1] : undefined;
}

function jarVersion(entry: string): string | undefined {
  const read = jarFacts.scanOf(entry);
  const version = read.kind === 'scan' ? read.scan.lombokVersion : undefined;
  return version !== undefined && 'value' in version ? version.value : undefined;
}

function versionIn(entry: string): string | undefined {
  return valueOr(() => {
    if (!existsSync(entry)) {
      return undefined;
    }
    return statSync(entry).isDirectory() ? directoryVersion(entry) : jarVersion(entry);
  }, undefined);
}

export function lombokVersionOf(entries: readonly string[]): string | undefined {
  for (const entry of entries) {
    const version = versionIn(entry);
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
