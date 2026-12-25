import { existsSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { childrenAt, parseXml } from '../../../../shared/ingest/report-records.mts';
import type { EngineEnvironment, EngineLaunch } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { MAVEN_REPORT_DIRECTORY, type MavenModule } from '../../maven/typed/maven-values.mts';
import {
  INDEX_REPORT,
  startIndexBuild,
  startedOrWarned,
  type IndexJoin,
  type IndexModule,
  type PlannedModule,
} from './index-run.mts';

export type MavenBuild = {
  readonly mavenRoot: string;
  readonly reactor: readonly MavenModule[];
  readonly built: readonly MavenModule[];
  readonly checked: readonly MavenModule[];
};

function idOf(mavenRoot: string, { basedir }: MavenModule): string {
  return path.relative(mavenRoot, basedir).replaceAll('\\', '/') || '.';
}

function plannedOf({ mavenRoot, built }: MavenBuild): (module: MavenModule) => PlannedModule {
  const ids = new Map(built.map((module) => [module.coordinates, idOf(mavenRoot, module)]));
  return (module) => ({
    id: idOf(mavenRoot, module),
    needs: textsOf(module['requires']).flatMap((required) => {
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
  const listed = reactor.flatMap(({ basedir }) => profileModules(basedir));
  return [...new Set(listed)]
    .filter((directory) => !active.has(directory))
    .map((directory) => path.relative(mavenRoot, directory).replaceAll('\\', '/'));
}

function rootsOf(module: MavenModule, name: 'sourceRoots' | 'testSourceRoots'): string[] {
  const kotlin = module['kotlin'];
  return [
    ...textsOf(module[name]),
    ...(kotlin === undefined ? [] : textsOf(fieldOf(kotlin, name))),
  ];
}

function moduleOf(module: MavenModule, planned: PlannedModule): IndexModule {
  const mainGenerated = foldersIn(path.join(module.buildDirectory, 'generated-sources'));
  const testGenerated = foldersIn(path.join(module.buildDirectory, 'generated-test-sources'));
  return {
    ...planned,
    published: module['published'] === true,
    sets: [
      {
        role: 'main',
        classes: [textOf(module['outputDirectory'])],
        sources: [...rootsOf(module, 'sourceRoots'), ...mainGenerated],
        generated: mainGenerated,
      },
      {
        role: 'test',
        classes: [textOf(module['testOutputDirectory'])],
        sources: [...rootsOf(module, 'testSourceRoots'), ...testGenerated],
        generated: testGenerated,
      },
    ],
    resources: [
      ...textsOf(module['resourceRoots']),
      path.join(module.basedir, 'src/test/resources'),
    ],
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
      planned: [...build.built.map(planned), ...inactive],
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
