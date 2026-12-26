import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { EngineCase } from './engine-case.mts';

export const REPOSITORY = path.resolve(import.meta.dirname, '../../../../../../..');
const PACKAGE_FILES = ['node_modules', 'package.json'];
const DEFAULT_CONFIG = 'tsconfig.json';

export type PlacedCase = {
  readonly tested: EngineCase;
  readonly shown: string;
  readonly file: string;
  readonly linted: string;
  readonly root: string;
  readonly project: string | undefined;
};

function rootOf({ parserOptions }: EngineCase): string {
  const { tsconfigRootDir } = parserOptions;
  return typeof tsconfigRootDir === 'string' ? tsconfigRootDir : REPOSITORY;
}

export function projectOf(tested: EngineCase): string | undefined {
  const { project, projectService } = tested.parserOptions;
  const named: unknown = Array.isArray(project) ? project[0] : project;
  if (typeof named === 'string') {
    return path.resolve(rootOf(tested), named);
  }
  return named === true || (projectService !== undefined && projectService !== false)
    ? path.resolve(rootOf(tested), DEFAULT_CONFIG)
    : undefined;
}

function contentOf(file: string): string | undefined {
  const isFile = statSync(file, { throwIfNoEntry: false })?.isFile() === true;
  return isFile ? readFileSync(file, 'utf8') : undefined;
}

function isTemporary(file: string): boolean {
  return file.startsWith(tmpdir() + path.sep) && !file.startsWith(REPOSITORY + path.sep);
}

function placeFor(linted: string, scratch: string, code: string): string {
  return isTemporary(linted) || contentOf(linted) === code ? linted : path.join(scratch, linted);
}

function folderOf({ filename }: EngineCase, index: number): string {
  return filename === undefined ? 'unnamed' : String(index);
}

export function placed(tested: EngineCase, index: number, scratch: string): PlacedCase {
  const name = tested.filename ?? `case-${String(index)}.${tested.extension}`;
  const linted = path.resolve(REPOSITORY, name);
  return {
    tested,
    shown: path.relative(REPOSITORY, linted),
    file: placeFor(linted, path.join(scratch, folderOf(tested, index)), tested.code),
    linted,
    root: rootOf(tested),
    project: projectOf(tested),
  };
}

function placeNeighbours({ file, linted }: PlacedCase): void {
  const folder = path.dirname(linted);
  if (file === linted || !existsSync(folder)) {
    return;
  }
  if (folder !== REPOSITORY) {
    cpSync(folder, path.dirname(file), { recursive: true });
    return;
  }
  for (const name of PACKAGE_FILES) {
    const link = path.join(path.dirname(file), name);
    if (!existsSync(link)) {
      symlinkSync(path.join(folder, name), link);
    }
  }
}

function write(one: PlacedCase, undo: (() => void)[]): void {
  const { file, tested } = one;
  const before = contentOf(file);
  if (before === tested.code) {
    return;
  }
  const made = mkdirSync(path.dirname(file), { recursive: true });
  undo.push(() => {
    if (before === undefined) {
      rmSync(made ?? file, { recursive: true, force: true });
    } else {
      writeFileSync(file, before);
    }
  });
  placeNeighbours(one);
  writeFileSync(file, tested.code);
}

export function withWritten<Result>(cases: readonly PlacedCase[], run: () => Result): Result {
  const undo: (() => void)[] = [];
  try {
    for (const one of cases) {
      write(one, undo);
    }
    return run();
  } finally {
    for (const restore of undo.reverse()) {
      restore();
    }
  }
}
