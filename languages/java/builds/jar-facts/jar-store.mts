import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { attempt, valueOr } from '../../../../shared/values/attempt/attempt.mts';
import {
  fieldOf,
  isText,
  listOf,
  optionalText,
  parseJson,
} from '../../../../shared/values/readers.mts';
import { PROBED_NAMES, type JarScan, type ProbedName } from './jar-scan.mts';

const FOLDER = 'jar-facts-1';
const KEY_ALGORITHM = 'sha256';
const SCAN_SUFFIX = '.scan.json';
const DIGEST_SUFFIX = '.digest';
const DIGEST_TEXT = /^[0-9a-f]{64}$/u;

export function jarKey(file: string): string | undefined {
  const stats = valueOr(() => statSync(file, { bigint: true }), undefined);
  return stats === undefined
    ? undefined
    : createHash(KEY_ALGORITHM)
        .update(
          [path.resolve(file), stats.size, stats.mtimeNs, stats.ino, stats.ctimeNs].join('\0'),
        )
        .digest('hex');
}

function fileOf(directory: string, key: string, suffix: string): string {
  return path.join(directory, FOLDER, `${key}${suffix}`);
}

function isProbed(value: unknown): value is ProbedName {
  return PROBED_NAMES.some((name) => name === value);
}

function scanFrom(value: unknown): JarScan | undefined {
  const manifest = fieldOf(value, 'manifest');
  const javaModule = fieldOf(value, 'javaModule');
  const holds = listOf(fieldOf(value, 'holds'));
  if (!isText(manifest) || typeof javaModule !== 'boolean' || !holds.every(isProbed)) {
    return undefined;
  }
  return {
    holds,
    javaModule,
    manifest,
    processors: optionalText(fieldOf(value, 'processors')),
    checkers: optionalText(fieldOf(value, 'checkers')),
  };
}

function written(file: string, text: string): void {
  const staged = `${file}.${String(process.pid)}.${Math.random().toString(36).slice(2)}.tmp`;
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(staged, text);
  renameSync(staged, file);
}

export function storedScan(directory: string, key: string): JarScan | undefined {
  return valueOr(
    () => scanFrom(parseJson(readFileSync(fileOf(directory, key, SCAN_SUFFIX), 'utf8'))),
    undefined,
  );
}

export function storeScan(directory: string, key: string, scan: JarScan): void {
  attempt(() => {
    written(fileOf(directory, key, SCAN_SUFFIX), JSON.stringify(scan));
  });
}

export function storedDigest(directory: string, key: string): string | undefined {
  const text = valueOr(() => readFileSync(fileOf(directory, key, DIGEST_SUFFIX), 'utf8'), '');
  return DIGEST_TEXT.test(text) ? text : undefined;
}

export function storeDigest(directory: string, key: string, digest: string): void {
  attempt(() => {
    written(fileOf(directory, key, DIGEST_SUFFIX), digest);
  });
}
