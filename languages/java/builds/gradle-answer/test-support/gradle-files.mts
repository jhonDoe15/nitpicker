import path from 'node:path';

type Files = Readonly<Record<string, string>>;
type SetNames = { readonly name: string; readonly classpath?: readonly string[] } & Readonly<
  Record<string, unknown>
>;

export const JDK = '/jdks/21';

function answeredSetFields(
  at: string,
  { name, classpath = [], ...more }: SetNames,
): Record<string, unknown> {
  const classes = path.join(at, 'build/classes/java', name);
  return {
    name,
    test: name !== 'main',
    sources: [path.join(at, 'src', name, 'java/demo/A.java')],
    sourceFolders: [path.join(at, 'src', name, 'java')],
    outsideFolders: [],
    resourceFolders: [path.join(at, 'src', name, 'resources')],
    classFolders: [classes],
    javaClasses: classes,
    compileClasspath: classpath,
    runtimeClasspath: [classes, ...classpath],
    processorPath: [`/jars/${name}-processor.jar`],
    processorOutput: path.join(at, 'build/generated/sources/annotationProcessor/java', name),
    javac: `${JDK}/bin/javac`,
    compiler: { release: '17', encoding: 'UTF-8', args: ['-parameters'] },
    ...more,
  };
}

export function answeredModuleFields(
  at: string,
  {
    name,
    sets,
    ...more
  }: { readonly name: string; readonly sets: readonly SetNames[] } & Readonly<
    Record<string, unknown>
  >,
): Record<string, unknown> {
  return {
    version: 1,
    path: `:${name}`,
    directory: at,
    buildDirectory: path.join(at, 'build'),
    buildFile: path.join(at, 'build.gradle.kts'),
    published: true,
    javaHome: JDK,
    requires: [],
    sets: sets.map((set) => answeredSetFields(at, set)),
    otherSets: [],
    writtenFolders: [],
    developmentClasspath: [],
    dependencies: [],
    ...more,
  };
}

export function answerFiles(
  modules: Readonly<Record<string, unknown>>,
  tools: unknown,
  others: unknown = [],
): Files {
  return {
    'other-projects.json': JSON.stringify(others),
    'unread-projects.json': JSON.stringify([{ path: ':phone', requires: [':app'] }]),
    'tools.json': JSON.stringify(tools),
    ...Object.fromEntries(
      Object.entries(modules).map(([key, module]) => [
        `modules/${key}.json`,
        JSON.stringify(module),
      ]),
    ),
  };
}
