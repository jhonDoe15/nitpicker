import { classFiles } from '../../builds/class-file/class-file.mts';
import { isInsideDirectory } from '../../../../shared/paths/contained-path.mts';
import type { CompileSet, Modular } from './compile-sets.mts';
import type { CompilerSettings } from './compiler-types.mts';

export type AnsweredSet = {
  readonly name: string;
  readonly test: boolean;
  readonly sources: readonly string[];
  /** The Java files of its folders that its filters keep, compiled or not. */
  readonly listed: readonly string[];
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

function classFoldersOf({ classFolders, classDirectory }: AnsweredSet): string[] {
  const others = classFolders.filter(
    (folder) => folder !== classDirectory && classFiles(folder).length > 0,
  );
  return [classDirectory, ...others];
}

/** The class folders of the main classes: javac's, then those of other languages, such as Kotlin's. */
export function mainClassFolders(
  module: WithAnsweredSets & { readonly outputDirectory: string },
): string[] {
  const main = mainSet(module);
  return main === undefined ? [module.outputDirectory] : classFoldersOf(main);
}

/** The class folders of the test source sets that `kept` selects; all of them when it is left out. */
export function testClassFolders(
  { answered, testOutputDirectory }: WithAnsweredSets & { readonly testOutputDirectory: string },
  kept: (set: AnsweredSet) => boolean = () => true,
): string[] {
  return answered === undefined
    ? [testOutputDirectory]
    : answered.sets.filter((set) => set.test && kept(set)).flatMap(classFoldersOf);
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

/** The files that an answered module's main or test source sets list, below `roots`; undefined for a Maven module. */
export function listedFiles(
  { answered }: WithAnsweredSets,
  { test, roots }: { readonly test: boolean; readonly roots: readonly string[] },
): string[] | undefined {
  const files = answered?.sets.filter((set) => set.test === test).flatMap((set) => set.listed);
  return files === undefined
    ? undefined
    : [...new Set(files)].filter((file) => roots.some((root) => isInsideDirectory(root, file)));
}
