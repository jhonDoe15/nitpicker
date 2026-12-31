import { guardCompiler } from '../errorprone/maven-compiler.mts';
import type { MavenModule } from '../typed/maven-values.mts';
import { type AnsweredSet, mainSet } from '../compile-sets/answered-sets.mts';

type LintedModule = Pick<MavenModule, 'answered'>;

function lintedSet(set: AnsweredSet): Readonly<Record<string, unknown>> {
  return {
    name: set.name,
    sources: set.listed,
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
        ...lintedSet(main),
        tests: (module.answered?.sets ?? []).filter((set) => set.test).map(lintedSet),
      };
}
