import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { springFacts } from '../spring/arch-rules-gate.mts';
import { relativeRoots } from '../paths/module-paths.mts';
import type { PinnedTools } from '../../catalog/java-build.mts';
import type { Classpaths, MavenModule } from '../typed/maven-values.mts';

type ManifestRequest = {
  readonly module: MavenModule;
  readonly classpaths: Classpaths;
  readonly pinned: PinnedTools;
};
type ManifestWrite = {
  readonly reportDir: string;
  readonly manifest: Readonly<Record<string, unknown>>;
  readonly testsFailed: boolean;
};

const GUAVA_JAR = /^guava-\d.*\.jar$/u;
const AWAITILITY_JAR = /^awaitility-\d.*\.jar$/u;
const REACTOR_JAR = /^reactor-core-.*\.jar$/u;

function hasJar(classpath: readonly string[], jar: RegExp): boolean {
  return classpath.some((entry) => jar.test(path.basename(entry)));
}

export function usesReactor(classpaths: Pick<Classpaths, 'mainCompile'>): boolean {
  return hasJar(classpaths.mainCompile, REACTOR_JAR);
}

type RootList = 'sourceRoots' | 'testSourceRoots';
type SourceRoots = Pick<MavenModule, 'basedir' | 'kotlin' | RootList>;

function kotlinOnly(module: SourceRoots, list: RootList): string[] {
  const own = module[list];
  return (module.kotlin?.[list] ?? []).filter((root) => !own.includes(root));
}

function springClasspath({ testRuntime, mainCompile, testCompile }: Classpaths): string[] {
  return [...new Set([...testRuntime, ...mainCompile, ...testCompile])];
}

function outsideRootsOf(module: MavenModule): Readonly<Record<string, unknown>> {
  const outside = module.outsideSourceRoots;
  return outside.length === 0 ? {} : { outsideSourceRoots: relativeRoots(module, outside) };
}

export function moduleSourceRoots(module: SourceRoots): Readonly<Record<string, unknown>> {
  return {
    sourceRoots: relativeRoots(module, module.sourceRoots),
    kotlinSourceRoots: relativeRoots(module, kotlinOnly(module, 'sourceRoots')),
    testSourceRoots: relativeRoots(module, module.testSourceRoots),
    kotlinTestSourceRoots: relativeRoots(module, kotlinOnly(module, 'testSourceRoots')),
  };
}

/** The roots of a module that its manifest lists and the source-only review rules read. */
export function moduleReviewRoots(
  module: SourceRoots & Pick<MavenModule, 'resourceRoots'>,
): Readonly<Record<string, unknown>> {
  return {
    ...moduleSourceRoots(module),
    resourceRoots: relativeRoots(module, module.resourceRoots),
  };
}

function testLibraries({ answered }: MavenModule, classpaths: Classpaths): readonly string[] {
  return answered === undefined
    ? classpaths.testCompile
    : (answered.sets.find(({ name }) => name === 'test')?.classpath ?? []);
}

function unrunSets(module: MavenModule): Readonly<Record<string, unknown>> {
  const sets = module.answered?.unrunTestSets ?? [];
  return sets.length === 0
    ? {}
    : {
        unrunTestSourceSets: sets.map(({ name, sourceRoots }) => ({
          name,
          roots: relativeRoots(module, [...sourceRoots]),
        })),
      };
}

export function moduleManifest({
  module,
  classpaths,
  pinned,
}: ManifestRequest): Readonly<Record<string, unknown>> {
  return {
    versions: pinned,
    ...(module.answered === undefined ? { build: 'maven' } : {}),
    ...moduleReviewRoots(module),
    ...outsideRootsOf(module),
    ...springFacts(classpaths),
    springClasspath: springClasspath(classpaths),
    effects: true,
    guava: hasJar(classpaths.mainCompile, GUAVA_JAR),
    testGuava: hasJar(testLibraries(module, classpaths), GUAVA_JAR),
    testAwaitility: hasJar(testLibraries(module, classpaths), AWAITILITY_JAR),
    published: module.published,
    runtimeModules: classpaths.runtimeModules,
    runsFailsafe: module.runsFailsafe,
    compiler: module.compiler,
    ...unrunSets(module),
  };
}

export function writeManifest({ reportDir, manifest, testsFailed }: ManifestWrite): void {
  writeFileSync(
    path.join(reportDir, 'manifest.json'),
    JSON.stringify({ ...manifest, ...(testsFailed ? { testsFailed: true } : {}) }),
  );
}
