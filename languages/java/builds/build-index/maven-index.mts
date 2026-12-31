import { existsSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { childrenAt, parseXml } from '../../../../shared/ingest/report-records.mts';
import type { EngineEnvironment, EngineLaunch } from '../../../../shared/engine/engine-run.mts';
import { generatedRoots } from '../../maven/generated/generated-roots.mts';
import {
  type AnsweredParts,
  MAVEN_REPORT_DIRECTORY,
  type MavenModule,
} from '../../maven/typed/maven-values.mts';
import {
  INDEX_REPORT,
  startIndexBuild,
  startedOrWarned,
  type IndexJoin,
  type IndexModule,
  type IndexSet,
  type PlannedModule,
} from './index-run.mts';

type PlacedModule = Pick<MavenModule, 'coordinates' | 'requires'> & { readonly basedir?: string };

export type MavenBuild = {
  readonly mavenRoot: string;
  readonly reactor: readonly MavenModule[];
  readonly built: readonly MavenModule[];
  readonly checked: readonly MavenModule[];
  /** Projects with code that no check reads, so what they use counts as used. */
  readonly unread?: readonly PlacedModule[];
};

function idOf(mavenRoot: string, { basedir, coordinates }: PlacedModule): string {
  return basedir === undefined
    ? `unread:${coordinates}`
    : path.relative(mavenRoot, basedir).replaceAll('\\', '/') || '.';
}

function plannedOf({
  mavenRoot,
  built,
  unread = [],
}: MavenBuild): (module: PlacedModule) => PlannedModule {
  const ids = new Map(
    [...built, ...unread].map((module) => [module.coordinates, idOf(mavenRoot, module)]),
  );
  return (module) => ({
    id: idOf(mavenRoot, module),
    needs: module.requires.flatMap((required) => {
      const id = ids.get(required);
      return id === undefined || required === module.coordinates ? [] : [id];
    }),
  });
}

function foldersIn(directory: string): string[] {
  return existsSync(directory)
    ? readdirSync(directory, { withFileTypes: true })
        .filter((entry) => entry.isDirectory())
        .map((entry) => path.join(directory, entry.name))
    : [];
}

function profileModules(basedir: string): string[] {
  const pom = path.join(basedir, 'pom.xml');
  if (!existsSync(pom)) {
    return [];
  }
  return childrenAt(parseXml(readFileSync(pom, 'utf8')), 'profiles', 'profile')
    .flatMap((profile) => childrenAt(profile, 'modules', 'module'))
    .flatMap(({ text }) => (text === undefined ? [] : [path.resolve(basedir, text)]))
    .map((target) =>
      statSync(target, { throwIfNoEntry: false })?.isFile() === true
        ? path.dirname(target)
        : target,
    );
}

function inactiveModules(mavenRoot: string, reactor: readonly MavenModule[]): string[] {
  const active = new Set(reactor.map(({ basedir }) => path.resolve(basedir)));
  const listed = reactor
    .filter(({ answered }) => answered === undefined)
    .flatMap(({ basedir }) => profileModules(basedir));
  return [...new Set(listed)]
    .filter((directory) => !active.has(directory))
    .map((directory) => path.relative(mavenRoot, directory).replaceAll('\\', '/'));
}

function rootsOf(module: MavenModule, name: 'sourceRoots' | 'testSourceRoots'): string[] {
  return [...module[name], ...(module.kotlin?.[name] ?? [])];
}

function answeredModule(
  module: MavenModule,
  { sets, otherSets: others }: AnsweredParts,
): Omit<IndexModule, keyof PlannedModule> {
  return {
    published: module.published,
    sets: [
      ...sets.map((set): IndexSet => {
        const processed = set.processorOutput === undefined ? [] : [set.processorOutput];
        return {
          role: set.test ? 'test' : 'main',
          classes: set.classFolders,
          sources: [...set.sourceRoots, ...processed],
          generated: [...generatedRoots(module, set.sourceRoots), ...processed],
        };
      }),
      ...others.map(({ sourceRoots }): IndexSet => ({
        role: 'main',
        classes: [],
        sources: sourceRoots,
        generated: generatedRoots(module, sourceRoots),
      })),
    ],
    resources: [...sets, ...others].flatMap(({ resourceRoots }) => resourceRoots),
  };
}

function moduleOf(module: MavenModule, planned: PlannedModule): IndexModule {
  if (module.answered !== undefined) {
    return { ...planned, ...answeredModule(module, module.answered) };
  }
  const mainGenerated = foldersIn(path.join(module.buildDirectory, 'generated-sources'));
  const testGenerated = foldersIn(path.join(module.buildDirectory, 'generated-test-sources'));
  return {
    ...planned,
    published: module.published,
    sets: [
      {
        role: 'main',
        classes: [module.outputDirectory],
        sources: [...rootsOf(module, 'sourceRoots'), ...mainGenerated],
        generated: mainGenerated,
      },
      {
        role: 'test',
        classes: [module.testOutputDirectory],
        sources: [...rootsOf(module, 'testSourceRoots'), ...testGenerated],
        generated: testGenerated,
      },
    ],
    resources: [...module.resourceRoots, path.join(module.basedir, 'src/test/resources')],
  };
}

export type MavenIndex = {
  readonly buildIndexReport: string;
  readonly awaitBuildIndex: IndexJoin;
};

type Send = {
  readonly report: string;
  readonly environment: EngineEnvironment;
  readonly launch: EngineLaunch | undefined;
};

function sendMavenBuild(build: MavenBuild, { report, environment, launch }: Send): IndexJoin {
  const planned = plannedOf(build);
  const everyId = build.built.map((module) => idOf(build.mavenRoot, module));
  const inactive = inactiveModules(build.mavenRoot, build.reactor).map((id) => ({
    id: `profile:${id}`,
    needs: everyId,
  }));
  return startIndexBuild(
    {
      planned: [...[...build.built, ...(build.unread ?? [])].map(planned), ...inactive],
      modules: build.checked.map((module) => moduleOf(module, planned(module))),
      report,
    },
    environment,
    launch,
  );
}

export function startMavenIndex(
  build: MavenBuild,
  environment: EngineEnvironment,
  launch?: EngineLaunch,
): MavenIndex {
  const report = path.join(build.mavenRoot, MAVEN_REPORT_DIRECTORY, INDEX_REPORT);
  rmSync(report, { force: true });
  const join = startedOrWarned(() => sendMavenBuild(build, { report, environment, launch }));
  return { buildIndexReport: report, awaitBuildIndex: join };
}
