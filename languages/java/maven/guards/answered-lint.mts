import { guardCompiler } from '../errorprone/maven-compiler.mts';
import { walkedRoots } from '../generated/walked-roots.mts';
import { javaFiles } from '../lint/java-files.mts';
import type { MavenModule } from '../typed/maven-values.mts';
import { type AnsweredSet, mainSet, withoutExcluded } from '../compile-sets/answered-sets.mts';

type LintedModule = Pick<MavenModule, 'answered' | 'basedir' | 'sourceRoots' | 'testSourceRoots'>;

function lintedSet(module: LintedModule, set: AnsweredSet): Readonly<Record<string, unknown>> {
  return {
    name: set.name,
    sources: withoutExcluded(module, javaFiles(walkedRoots(module, set.sourceRoots))),
    generatedSources: set.processorOutput === undefined ? [] : [set.processorOutput],
    classDirectory: set.classDirectory,
    classpath: set.classpath,
    processorPath: set.processorPath,
    javac: set.javac,
    compiler: guardCompiler(set.compiler),
  };
}

/** The parts of a lint plan that the build tool answered itself, or nothing when it was not asked. */
export function answeredLint(module: LintedModule): Readonly<Record<string, unknown>> {
  const main = mainSet(module);
  return main === undefined
    ? {}
    : {
        ...lintedSet(module, main),
        tests: (module.answered?.sets ?? [])
          .filter((set) => set.test)
          .map((set) => lintedSet(module, set)),
      };
}
