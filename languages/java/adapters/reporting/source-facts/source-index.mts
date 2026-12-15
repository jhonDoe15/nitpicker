import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { projectFilesUnder as projectFilesUnderUntyped } from '../../../../../shared/project-files/project-files.mts';
import { parseJava, type JavaSource } from './java-model.mts';

const projectFilesUnder: (root: string) => string[] = projectFilesUnderUntyped;

export type SourceIndex = {
  readonly files: () => readonly string[];
  readonly source: (file: string) => JavaSource | undefined;
};

export type IndexRoots = {
  readonly projectRoot: string;
  readonly sourceRoots: readonly string[];
};

function readSource(projectRoot: string, file: string): JavaSource | undefined {
  const base = path.resolve(projectRoot);
  const absolute = path.resolve(base, file);
  if (!absolute.startsWith(base + path.sep)) {
    return undefined;
  }
  return file.endsWith('.java') && existsSync(absolute)
    ? parseJava(readFileSync(absolute, 'utf8'))
    : undefined;
}

export function sourceIndex({ projectRoot, sourceRoots }: IndexRoots): SourceIndex {
  const parsed = new Map<string, JavaSource | undefined>();
  let listed: string[] | undefined;
  function files(): string[] {
    listed ??= sourceRoots.flatMap((root) => {
      const base = path.resolve(projectRoot, root);
      return projectFilesUnder(base)
        .filter((file) => file.endsWith('.java'))
        .map((file) => path.relative(projectRoot, file).split(path.sep).join('/'));
    });
    return listed;
  }
  function source(file: string): JavaSource | undefined {
    if (!parsed.has(file)) {
      parsed.set(file, readSource(projectRoot, file));
    }
    return parsed.get(file);
  }
  return { files, source };
}

/** An index over texts already read, such as the main sources a review rule scans. A text is parsed
 * the first time it is asked for, so a rule that finds no candidate parses nothing. */
export function textIndex(texts: readonly { file: string; text: string }[]): SourceIndex {
  const byFile = new Map(texts.map((entry) => [entry.file, entry]));
  const parsed = new Map<string, JavaSource>();
  function source(file: string): JavaSource | undefined {
    const entry = byFile.get(file);
    if (entry === undefined) {
      return undefined;
    }
    const found = parsed.get(file) ?? parseJava(entry.text);
    parsed.set(file, found);
    return found;
  }
  return { files: () => [...byFile.keys()], source };
}

const shared = new WeakMap<object, SourceIndex>();

/** One index over every module's source roots per run: the modules of a run share the same root list,
 * so an index built for the first module serves the rest. Without that list, the module's own roots. */
export function sharedSourceIndex(
  projectRoot: string,
  allRoots: unknown,
  moduleRoots: readonly string[],
): SourceIndex {
  if (!Array.isArray(allRoots)) {
    return sourceIndex({ projectRoot, sourceRoots: moduleRoots });
  }
  const roots = allRoots.filter((root): root is string => typeof root === 'string');
  const found = shared.get(allRoots) ?? sourceIndex({ projectRoot, sourceRoots: roots });
  shared.set(allRoots, found);
  return found;
}
