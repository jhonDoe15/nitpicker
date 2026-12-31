import type { CompileSet, Modular } from './compile-sets.mts';
import type { CompilerSettings } from './compiler-types.mts';

export type AnsweredSet = {
  readonly name: string;
  readonly test: boolean;
  readonly sources: readonly string[];
  readonly excluded: readonly string[];
  readonly sourceRoots: readonly string[];
  readonly resourceRoots: readonly string[];
  readonly classFolders: readonly string[];
  readonly classDirectory: string;
  readonly classpath: readonly string[];
  readonly processorPath: readonly string[];
  readonly processorOutput: string | undefined;
  readonly javac: string;
  readonly compiler: CompilerSettings;
};
/** A source set that no check compiles, which still uses classes of the ones that are checked. */
export type SourceFolders = {
  readonly sourceRoots: readonly string[];
  readonly resourceRoots: readonly string[];
};
export type WithAnsweredSets = {
  readonly answered?:
    | { readonly sets: readonly AnsweredSet[]; readonly writtenFolders?: readonly string[] }
    | undefined;
};

export function mainSet({ answered }: WithAnsweredSets): AnsweredSet | undefined {
  return answered?.sets.find((set) => !set.test);
}

export function answeredCompileSet(
  set: AnsweredSet,
  main: AnsweredSet | undefined,
  modular: Modular,
): Omit<CompileSet, 'sources' | 'modular'> & {
  readonly files: readonly string[];
  readonly modular: Modular;
} {
  const own = set.test && main !== undefined ? [main.classDirectory] : [];
  return {
    name: set.name,
    roots: set.sourceRoots,
    files: set.sources,
    compiler: set.compiler,
    classpath: set.test ? set.classpath : [...set.classpath, set.classDirectory],
    ...(set.test ? { compiled: [set.classDirectory] } : {}),
    own: [...own, set.classDirectory],
    test: set.test,
    modular: set.test ? false : modular,
    processorPath: set.processorPath,
    processorOutput: set.processorOutput,
  };
}

/** Drops the files that the project's source sets leave out of their own folders. */
export function withoutExcluded(
  { answered }: WithAnsweredSets,
  files: readonly string[],
): string[] {
  const excluded = new Set(answered?.sets.flatMap((set) => set.excluded));
  return files.filter((file) => !excluded.has(file));
}
