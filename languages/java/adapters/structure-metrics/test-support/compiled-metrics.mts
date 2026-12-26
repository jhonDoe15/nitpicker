import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { programSources } from '../../../maven/programs/helper-programs.mts';

const HASH_LENGTH = 16;
const COMPILATION_TIMEOUT_MS = 30_000;
const METRICS_TIMEOUT_MS = 120_000;
const PROGRAMS = path.resolve(import.meta.dirname, '../../../gradle');
const METRICS_SOURCES = [
  path.join(PROGRAMS, 'StructureMetrics.java'),
  ...programSources(path.join(PROGRAMS, 'structure'), { recursive: true }),
];

function placeCompiled(staging: string, classes: string): void {
  try {
    renameSync(staging, classes);
  } catch (error) {
    rmSync(staging, { recursive: true, force: true });
    if (!existsSync(classes)) {
      throw new Error(`could not place the compiled metrics at ${classes}`, { cause: error });
    }
  }
}

export function compiledMetrics(): string {
  const digest = createHash('sha256');
  for (const source of METRICS_SOURCES) {
    digest.update(readFileSync(source));
  }
  const hash = digest.digest('hex').slice(0, HASH_LENGTH);
  const classes = path.join(tmpdir(), `nitpicker-structure-metrics-${hash}`);
  if (existsSync(classes)) {
    return classes;
  }
  const staging = mkdtempSync(`${classes}-`);
  const compiled = spawnSync('javac', ['-d', staging, ...METRICS_SOURCES], {
    encoding: 'utf8',
    timeout: COMPILATION_TIMEOUT_MS,
  });
  if (compiled.status !== 0) {
    throw new Error(`javac failed: ${compiled.stderr}`);
  }
  placeCompiled(staging, classes);
  return classes;
}

export function runMetrics(
  classes: string,
  { cwd, args }: { readonly cwd: string; readonly args: readonly string[] },
): { readonly status: SpawnSyncReturns<string>['status']; readonly stderr: string } {
  const result = spawnSync('java', ['-cp', classes, 'StructureMetrics', ...args], {
    cwd,
    encoding: 'utf8',
    timeout: METRICS_TIMEOUT_MS,
  });
  const stderr = result.stderr
    .split('\n')
    .filter((line) => !line.startsWith('Picked up '))
    .join('\n');
  return { status: result.status, stderr };
}
