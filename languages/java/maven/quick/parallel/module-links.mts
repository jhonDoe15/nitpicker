import path from 'node:path';
import type { XmlElement } from '../../../../../shared/ingest/report-records.mts';
import { childAt, childrenNamed } from '../../../../../shared/ingest/report-records.mts';
import { isFile, isStrictlyInside } from '../../../../../shared/filesystem.mts';
import { executionsOf, pluginsOf, textAt } from '../../configuration/pom-elements.mts';
import type { MavenModule, ModuleLinks } from '../../typed/maven-values.mts';
import { runsByTest } from './parallel-plugins.mts';

type LinkedModule = Pick<
  MavenModule,
  'basedir' | 'buildDirectory' | 'coordinates' | 'links' | 'packaging'
>;

const SKIPPED_PLUGINS = new Set([
  'com.github.spotbugs:spotbugs-maven-plugin',
  'org.apache.maven.plugins:maven-checkstyle-plugin',
  'org.apache.maven.plugins:maven-pmd-plugin',
  'org.apache.maven.plugins:maven-surefire-plugin',
  'org.jacoco:jacoco-maven-plugin',
]);
const SEPARATORS = /[\s,:;=]+/u;
const HOST = /^\/\/[^/]/u;
const UNRESOLVED_FOLDER = /\$\{[^}]+\}[\\/]/u;
const PARENT_SEGMENT = /(?:^|[\\/])\.\.(?:[\\/]|$)/u;

function withDescendants(element: XmlElement): XmlElement[] {
  return [element, ...element.children.flatMap(withDescendants)];
}

function configurationsOf(plugin: XmlElement): XmlElement[] {
  const executions = executionsOf(plugin);
  const run = executions.filter(runsByTest);
  const holders = executions.length > 0 && run.length === 0 ? [] : [plugin, ...run];
  return holders.flatMap((holder) => childrenNamed(holder, 'configuration'));
}

function buildElements(project: XmlElement): XmlElement[] {
  const own = (childAt(project, 'build')?.children ?? []).filter(
    ({ name }) => name !== 'plugins' && name !== 'pluginManagement',
  );
  const configured = [...pluginsOf(project)]
    .filter(([name]) => !SKIPPED_PLUGINS.has(name))
    .flatMap(([, plugin]) => configurationsOf(plugin));
  return [...own, ...configured].flatMap(withDescendants);
}

function namesOutside(word: string): boolean {
  return PARENT_SEGMENT.test(word) || (path.isAbsolute(word) && !word.includes('*'));
}

function outsidePaths(text: string, basedir: string): string[] {
  return text
    .split(SEPARATORS)
    .filter((word) => !HOST.test(word))
    .flatMap((word) => {
      if (UNRESOLVED_FOLDER.test(word)) {
        return [word];
      }
      const target = path.resolve(basedir, word);
      const own = target === basedir || isStrictlyInside(basedir, target);
      return !namesOutside(word) || own || path.basename(target) === '.git' ? [] : [target];
    });
}

export function moduleLinks(
  project: XmlElement,
  { basedir, requires }: { readonly basedir: string; readonly requires: readonly string[] },
): ModuleLinks {
  const elements = buildElements(project);
  const artifacts = elements
    .filter((element) => childAt(element, 'artifactId') !== undefined)
    .map(
      (element) => `${String(textAt(element, 'groupId'))}:${String(textAt(element, 'artifactId'))}`,
    )
    .filter((artifact) => !requires.includes(artifact));
  const paths = elements.flatMap(({ text }) =>
    text === undefined ? [] : outsidePaths(text, basedir),
  );
  return { artifacts: [...new Set(artifacts)], paths: [...new Set(paths)] };
}

export function hasHiddenLinks(reactor: readonly LinkedModule[]): boolean {
  const built = new Set(reactor.map(({ coordinates }) => coordinates));
  const compiled = reactor.filter(({ packaging }) => packaging !== 'pom');
  const isSharedFile = (file: string) =>
    isFile(file) &&
    !compiled.some(
      ({ basedir, buildDirectory }) =>
        isStrictlyInside(basedir, file) || isStrictlyInside(buildDirectory, file),
    );
  const holdsAnother = compiled.some((outer) =>
    reactor.some((inner) => isStrictlyInside(outer.basedir, inner.basedir)),
  );
  return (
    holdsAnother ||
    reactor.some(
      ({ links }) =>
        links.artifacts.some((artifact) => built.has(artifact)) || !links.paths.every(isSharedFile),
    )
  );
}
