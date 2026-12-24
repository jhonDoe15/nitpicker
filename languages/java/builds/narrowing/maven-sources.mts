import path from 'node:path';
import {
  childAt,
  childrenAt,
  parseXml,
  type XmlElement,
} from '../../../../shared/ingest/report-records.mts';
import { valueOr } from '../../../../shared/values/attempt/attempt.mts';
import type { FileReader } from '../typed/narrowing-types.mts';

type Context = { readonly project: XmlElement; readonly module: string };
type Adder = { readonly plugin: string; readonly container: string; readonly item: string };

const SOURCE = 'source';
const BUILD = 'build';
const PLUGINS = 'plugins';
const PLUGIN = 'plugin';
const BASEDIR = /^\$\{(?:project\.)?basedir\}\/?/u;
const PLUGIN_LISTS = [
  [BUILD, PLUGINS, PLUGIN],
  [BUILD, 'pluginManagement', PLUGINS, PLUGIN],
];

export function mavenTextsOf(
  element: XmlElement | undefined,
  ...names: readonly string[]
): string[] {
  return childrenAt(element, ...names)
    .map((child) => child.text?.trim())
    .filter((text): text is string => text !== undefined && text !== '');
}

function activeProfiles(project: XmlElement): XmlElement[] {
  return childrenAt(project, 'profiles', 'profile').filter(
    (profile) => childAt(profile, 'activation', 'activeByDefault')?.text?.trim() === 'true',
  );
}

function owners(project: XmlElement): XmlElement[] {
  return [project, ...activeProfiles(project)];
}

function allPlugins(project: XmlElement): XmlElement[] {
  return owners(project).flatMap((owner) =>
    PLUGIN_LISTS.flatMap((names) => childrenAt(owner, ...names)),
  );
}

export function configurations(plugin: XmlElement): XmlElement[] {
  return [
    childAt(plugin, 'configuration'),
    ...childrenAt(plugin, 'executions', 'execution').map((execution) =>
      childAt(execution, 'configuration'),
    ),
  ].filter((configuration) => configuration !== undefined);
}

export function pluginsNamed(project: XmlElement, names: ReadonlySet<string>): XmlElement[] {
  return allPlugins(project).filter((plugin) => {
    const artifact = childAt(plugin, 'artifactId')?.text;
    return artifact !== undefined && names.has(artifact);
  });
}

function resolvedRoot(module: string, value: string): string | undefined {
  const relative = path.posix.normalize(value.replace(BASEDIR, ''));
  if (relative.includes('$') || relative.startsWith('/') || relative.startsWith('..')) {
    return undefined;
  }
  return module === '.' ? relative : path.posix.join(module, relative);
}

function helperRoots(
  project: XmlElement,
  module: string,
  { plugin, container, item }: Adder,
): string[] {
  return pluginsNamed(project, new Set([plugin]))
    .flatMap((entry) => configurations(entry))
    .flatMap((configuration) => mavenTextsOf(configuration, container, item))
    .map((value) => resolvedRoot(module, value))
    .filter((root) => root !== undefined);
}

function declaredDirectory(project: XmlElement, directory: string): string | undefined {
  return owners(project)
    .map((owner) => childAt(owner, BUILD, directory)?.text?.trim())
    .findLast((value) => value !== undefined && value !== '');
}

function setRoots(
  { project, module }: Context,
  {
    directory,
    fallback,
    adders,
  }: {
    readonly directory: string;
    readonly fallback: string;
    readonly adders: readonly Adder[];
  },
): string[] {
  const declared = declaredDirectory(project, directory);
  const roots = [
    resolvedRoot(module, declared ?? fallback),
    ...adders.flatMap((adder) => helperRoots(project, module, adder)),
  ].filter((root) => root !== undefined);
  return [...new Set(roots)];
}

function projectRoots(context: Context): string[] {
  return [
    ...setRoots(context, {
      directory: 'sourceDirectory',
      fallback: 'src/main/java',
      adders: [
        { plugin: 'build-helper-maven-plugin', container: 'sources', item: SOURCE },
        { plugin: 'kotlin-maven-plugin', container: 'sourceDirs', item: 'sourceDir' },
      ],
    }),
    ...setRoots(context, {
      directory: 'testSourceDirectory',
      fallback: 'src/test/java',
      adders: [{ plugin: 'build-helper-maven-plugin', container: 'sources', item: SOURCE }],
    }),
  ];
}

function parsed(text: string | undefined): XmlElement | undefined {
  return text === undefined ? undefined : valueOr(() => parseXml(text), undefined);
}

export function mavenSourceRoots(files: readonly string[], readFile: FileReader): string[] {
  return files
    .filter((file) => /(?:^|\/)pom\.xml$/u.test(file))
    .flatMap((file) => {
      const project = parsed(readFile(file));
      return project?.name === 'project'
        ? projectRoots({ project, module: path.posix.dirname(file) })
        : [];
    });
}
