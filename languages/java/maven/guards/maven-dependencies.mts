import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { classFiles } from '../../builds/class-file/class-file.mts';
import { referencedNames, usesArchive } from '../../builds/classes/class-references.mts';
import {
  type XmlElement,
  childrenNamed,
  parseXml,
} from '../../../../shared/ingest/report-records.mts';
import type { MavenDependency } from '../configuration/maven-classpaths.mts';
import { answeredDependencies } from './answered-dependencies.mts';
import type { MavenModule } from '../typed/maven-values.mts';

type Declared = {
  readonly group: string;
  readonly name: string;
  readonly scope: string;
  readonly optional: boolean;
};
type Artifact = { readonly groupId: string | undefined; readonly artifactId: string | undefined };
type ResolvedJar = Pick<MavenDependency, 'groupId' | 'artifactId' | 'scope' | 'file'>;
type Usage = {
  readonly resolved: readonly ResolvedJar[];
  readonly names: ReadonlySet<string>;
};
type DependencyRun = {
  readonly module: Pick<MavenModule, 'basedir' | 'pomFile' | 'outputDirectory' | 'answered'>;
  readonly resolved: readonly ResolvedJar[];
  readonly reactor: readonly string[];
};

const COMPILE_SCOPE = 'compile';
const GROUP_ID = 'groupId';

function childText(element: XmlElement, name: string): string | undefined {
  return childrenNamed(element, name)[0]?.text;
}

export function declaredDependencies(pomText: string): Declared[] {
  const project = parseXml(pomText);
  const list = childrenNamed(project, 'dependencies')[0];
  return (list === undefined ? [] : childrenNamed(list, 'dependency'))
    .map((dependency) => ({
      group: childText(dependency, GROUP_ID) ?? '',
      name: childText(dependency, 'artifactId') ?? '',
      scope: childText(dependency, 'scope') ?? COMPILE_SCOPE,
      optional: childText(dependency, 'optional') === 'true',
    }))
    .filter((dependency) => dependency.scope === COMPILE_SCOPE && !dependency.optional);
}

function sameArtifact(declared: Declared, resolved: Artifact): boolean {
  return (
    resolved.artifactId === declared.name &&
    (declared.group.includes('${') || resolved.groupId === declared.group)
  );
}

function isArchive(file: string): boolean {
  return existsSync(file) && (file.endsWith('.jar') || statSync(file).isDirectory());
}

function declaredEntry(declared: Declared, { resolved, names }: Usage): Record<string, unknown> {
  const archives = resolved
    .filter((entry) => entry.scope === COMPILE_SCOPE && sameArtifact(declared, entry))
    .map((entry) => entry.file)
    .filter((file) => isArchive(file));
  const match = resolved.find((entry) => sameArtifact(declared, entry));
  return {
    configuration: COMPILE_SCOPE,
    group: match?.groupId ?? declared.group,
    name: declared.name,
    archives: archives.map((file) => path.basename(file)),
    used: archives.some((archive) => usesArchive(archive, names)),
  };
}

function splitCoordinates(coordinates: string): Artifact {
  const [groupId, artifactId] = coordinates.split(':');
  return { groupId, artifactId };
}

export function dependencyReport({
  module,
  resolved,
  reactor,
}: DependencyRun): Record<string, unknown> {
  const { basedir, pomFile, outputDirectory } = module;
  if (module.answered !== undefined) {
    return answeredDependencies({
      ...module,
      basedir: module.answered.projectRoot,
      declared: module.answered.dependencies,
    });
  }
  const names = referencedNames([outputDirectory]);
  const declared = declaredDependencies(readFileSync(pomFile, 'utf8')).filter(
    (dependency) =>
      !reactor.some((coordinates) => sameArtifact(dependency, splitCoordinates(coordinates))),
  );
  return {
    build: 'maven',
    buildFile: path.relative(basedir, pomFile).split(path.sep).join('/'),
    analyzed: classFiles(outputDirectory).length > 0,
    declared: declared.map((dependency) => declaredEntry(dependency, { resolved, names })),
  };
}

export function runDependencies({
  reportDir,
  ...run
}: DependencyRun & { readonly reportDir: string }): void {
  writeFileSync(path.join(reportDir, 'dependencies.json'), JSON.stringify(dependencyReport(run)));
}
