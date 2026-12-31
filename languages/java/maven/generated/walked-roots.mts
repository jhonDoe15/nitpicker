import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { isDirectory } from '../../../../shared/filesystem.mts';
import { depthFirst } from '../../../../shared/traversal.mts';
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
  readonly answered?:
    | {
        readonly writtenFolders?: readonly string[];
        readonly buildFolders?: readonly string[];
      }
    | undefined;
};

const JVM_SOURCE = /\.(?:java|kt)$/u;

function isWalked(entry: string): boolean {
  return !path.basename(entry).startsWith('.') && (isDirectory(entry) || JVM_SOURCE.test(entry));
}

function withoutInner(root: string, apart: readonly string[]): string[] {
  function holdsInner(directory: string): boolean {
    return apart.some((inner) => strictlyInside(directory, inner)) && existsSync(directory);
  }
  function childrenOf(directory: string): string[] {
    return holdsInner(directory)
      ? readdirSync(directory)
          .map((name) => path.join(directory, name))
          .filter((child) => isWalked(child) && !apart.includes(child))
          .toSorted()
      : [];
  }
  return [...depthFirst(root, childrenOf)].filter((directory) => !holdsInner(directory));
}

export function walkedRoots(module: SourceLocation, roots: readonly string[]): string[] {
  const apart = [
    buildDirectoryOf(module),
    ...textsOf(module.sourceRoots),
    ...textsOf(module.testSourceRoots),
    ...(module.answered?.writtenFolders ?? []),
    ...(module.answered?.buildFolders ?? []),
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
