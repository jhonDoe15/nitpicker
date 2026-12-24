import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { isDirectory } from '../../../../shared/filesystem.mts';
import { textsOf } from '../../../../shared/values/readers.mts';
import {
  buildDirectoryOf,
  handWrittenRoots,
  strictlyInside,
  type GeneratedLocation,
} from './generated-roots.mts';

type SourceLocation = GeneratedLocation & {
  readonly sourceRoots?: unknown;
  readonly testSourceRoots?: unknown;
};

const JVM_SOURCE = /\.(?:java|kt)$/u;

function isWalked(entry: string): boolean {
  return !path.basename(entry).startsWith('.') && (isDirectory(entry) || JVM_SOURCE.test(entry));
}

function walkedEntries(directory: string): string[] {
  return readdirSync(directory)
    .map((name) => path.join(directory, name))
    .filter(isWalked);
}

function withoutInner(root: string, apart: ReadonlySet<string>): string[] {
  const pending = [root];
  const kept: string[] = [];
  for (const current of pending) {
    const holdsInner = [...apart].some((directory) => strictlyInside(current, directory));
    if (holdsInner && existsSync(current)) {
      pending.push(...walkedEntries(current).filter((entry) => !apart.has(entry)));
    } else {
      kept.push(current);
    }
  }
  return kept.toSorted();
}

export function walkedRoots(module: SourceLocation, roots: readonly string[]): string[] {
  const declared = [
    buildDirectoryOf(module),
    ...textsOf(module.sourceRoots),
    ...textsOf(module.testSourceRoots),
  ];
  const apart = new Set(declared.map((directory) => path.resolve(module.basedir, directory)));
  return roots.flatMap((root) => withoutInner(root, apart));
}

export function lintedRoots(
  module: SourceLocation,
  roots: readonly string[],
  configs: unknown,
): string[] {
  return walkedRoots(module, handWrittenRoots(module, roots, configs));
}
