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

function withoutInner(root: string, apart: readonly string[]): string[] {
  const inner = apart.filter((directory) => strictlyInside(root, directory));
  if (inner.length === 0 || !existsSync(root)) {
    return [root];
  }
  return readdirSync(root)
    .map((name) => path.join(root, name))
    .filter((child) => isWalked(child) && !inner.includes(child))
    .toSorted()
    .flatMap((child) => withoutInner(child, inner));
}

export function walkedRoots(module: SourceLocation, roots: readonly string[]): string[] {
  const apart = [
    buildDirectoryOf(module),
    ...textsOf(module.sourceRoots),
    ...textsOf(module.testSourceRoots),
  ].map((directory) => path.resolve(module.basedir, directory));
  return roots.flatMap((root) => withoutInner(root, apart));
}

export function lintedRoots(
  module: SourceLocation,
  roots: readonly string[],
  configs: unknown,
): string[] {
  return walkedRoots(module, handWrittenRoots(module, roots, configs));
}
