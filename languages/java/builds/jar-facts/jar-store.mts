import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { createHash, randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { attempt, valueOr } from '../../../../shared/values/attempt/attempt.mts';
import { fieldOf, isText, objectOf, parseJson } from '../../../../shared/values/readers.mts';
import { PROBED_NAMES, type Fact, type JarScan, type ProbedName } from './jar-scan.mts';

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

function factFrom<Value>(
  value: unknown,
  accepts: (candidate: unknown) => candidate is Value,
): Fact<Value> | undefined {
  const failed = fieldOf(value, 'failed');
  if (isText(failed)) {
    return { failed };
  }
  const held = fieldOf(value, 'value');
  return objectOf(value) !== undefined && accepts(held) ? { value: held } : undefined;
}

function isFlag(value: unknown): value is boolean {
  return typeof value === 'boolean';
}

function isOptionalText(value: unknown): value is string | undefined {
  return value === undefined || isText(value);
}

function scanFrom(value: unknown): JarScan | undefined {
  const holds = fieldOf(value, 'holds');
  const javaModule = factFrom(fieldOf(value, 'javaModule'), isFlag);
  const lombokVersion = factFrom(fieldOf(value, 'lombokVersion'), isOptionalText);
  const lombokVersionExact = factFrom(fieldOf(value, 'lombokVersionExact'), isOptionalText);
  const processors = factFrom(fieldOf(value, 'processors'), isOptionalText);
  const checkers = factFrom(fieldOf(value, 'checkers'), isOptionalText);
  if (
    !Array.isArray(holds) ||
    !holds.every(isProbed) ||
    javaModule === undefined ||
    lombokVersion === undefined ||
    lombokVersionExact === undefined ||
    processors === undefined ||
    checkers === undefined
  ) {
    return undefined;
  }
  return { holds, javaModule, lombokVersion, lombokVersionExact, processors, checkers };
}

function written(directory: string, file: string, text: string): void {
  if (!statSync(directory).isDirectory()) {
    return;
  }
  const staged = `${file}.${String(process.pid)}.${randomUUID()}.tmp`;
  mkdirSync(path.dirname(file), { recursive: true });
  try {
    writeFileSync(staged, text);
    renameSync(staged, file);
  } finally {
    rmSync(staged, { force: true });
  }
}

export function storedScan(directory: string, key: string): JarScan | undefined {
  return valueOr(
    () => scanFrom(parseJson(readFileSync(fileOf(directory, key, SCAN_SUFFIX), 'utf8'))),
    undefined,
  );
}

export function storeScan(directory: string, key: string, scan: JarScan): void {
  attempt(() => {
    written(directory, fileOf(directory, key, SCAN_SUFFIX), JSON.stringify(scan));
  });
}

export function storedDigest(directory: string, key: string): string | undefined {
  const text = valueOr(() => readFileSync(fileOf(directory, key, DIGEST_SUFFIX), 'utf8'), '');
  return DIGEST_TEXT.test(text) ? text : undefined;
}

export function storeDigest(directory: string, key: string, digest: string): void {
  attempt(() => {
    written(directory, fileOf(directory, key, DIGEST_SUFFIX), digest);
  });
}

export function storedText(directory: string, key: string, suffix: string): string | undefined {
  return valueOr(() => readFileSync(fileOf(directory, key, suffix), 'utf8'), undefined);
}

export function storeText(
  location: { readonly directory: string; readonly key: string; readonly suffix: string },
  text: string,
): void {
  attempt(() => {
    const { directory, key, suffix } = location;
    written(directory, fileOf(directory, key, suffix), text);
  });
}

export function sharedDirectory(): string | undefined {
  const directory = process.env[SHARED_BUILD_DIRECTORY_ENVIRONMENT];
  return directory === undefined || directory.length === 0 ? undefined : directory;
}
