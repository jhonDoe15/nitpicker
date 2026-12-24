import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import type { EngineEnvironment } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { MAVEN_REPORT_DIRECTORY, type MavenModule } from '../../maven/typed/maven-values.mts';
import { INDEX_REPORT } from './gradle-index.mts';
import { indexBuild, type IndexModule, type PlannedModule } from './index-run.mts';

export type MavenBuild = {
  readonly mavenRoot: string;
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

function moduleOf(module: MavenModule, planned: PlannedModule): IndexModule {
  const kotlin = module['kotlin'];
  const rootsOf = (name: string): string[] => [
    ...textsOf(module[name]),
    ...(kotlin === undefined ? [] : textsOf(fieldOf(kotlin, name))),
  ];
  const mainGenerated = foldersIn(path.join(module.buildDirectory, 'generated-sources'));
  const testGenerated = foldersIn(path.join(module.buildDirectory, 'generated-test-sources'));
  return {
    ...planned,
    published: module['published'] === true,
    sets: [
      {
        role: 'main',
        classes: [textOf(module['outputDirectory'])],
        sources: [...rootsOf('sourceRoots'), ...mainGenerated],
        generated: mainGenerated,
      },
      {
        role: 'test',
        classes: [textOf(module['testOutputDirectory'])],
        sources: [...rootsOf('testSourceRoots'), ...testGenerated],
        generated: testGenerated,
      },
    ],
    resources: [
      ...textsOf(module['resourceRoots']),
      path.join(module.basedir, 'src/test/resources'),
    ],
  };
}

export function indexMavenBuild(build: MavenBuild, environment: EngineEnvironment): void {
  const planned = plannedOf(build);
  indexBuild(
    {
      planned: build.built.map(planned),
      modules: build.checked.map((module) => moduleOf(module, planned(module))),
      report: path.join(build.mavenRoot, MAVEN_REPORT_DIRECTORY, INDEX_REPORT),
    },
    environment,
  );
}
