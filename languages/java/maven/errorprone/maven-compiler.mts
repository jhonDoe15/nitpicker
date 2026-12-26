import {
  type XmlElement,
  childAt,
  childrenAt,
  childrenNamed,
} from '../../../../shared/ingest/report-records.mts';
import type {
  CompilerLevel,
  CompilerSettings,
  ExtraCompile,
  SourcePatterns,
} from '../compile-sets/compiler-types.mts';
import { executionsWithGoal, textAt } from '../configuration/pom-elements.mts';
import { escapeXml } from '../../../../shared/xml/xml-write.mts';

const ARTIFACT_ID = 'artifactId';

const COMPILER = 'maven-compiler-plugin';
const CENTRAL = 'central';
const CONFIGURATION = 'configuration';
const PROPERTIES = 'properties';
const PLACEHOLDER_OPEN = ['$', '{'].join('');

type Setting = (name: string, property: string) => string | undefined;
type GuardCompiler = CompilerLevel & {
  readonly encoding: string | undefined;
  readonly args: string[];
};

function compilerPlugin(project: XmlElement): XmlElement | undefined {
  return childrenAt(project, 'build', 'plugins', 'plugin').find(
    (candidate) => textAt(candidate, ARTIFACT_ID) === COMPILER,
  );
}

function compilerConfigurations(plugin: XmlElement | undefined, executionId: string): XmlElement[] {
  const execution = childrenAt(plugin, 'executions', 'execution').find(
    (candidate) => textAt(candidate, 'id') === executionId,
  );
  return [childAt(execution, CONFIGURATION), childAt(plugin, CONFIGURATION)].filter(
    (configuration) => configuration !== undefined,
  );
}

const UNSTATED_PLUGIN_MAJOR = '3';
const NO_DEFAULT_LEVEL_MAJOR = 4;
const DEFAULT_SOURCE_LEVEL = '8';

function defaultLevel(pluginVersion: string | undefined): string | undefined {
  const major = Number((pluginVersion ?? UNSTATED_PLUGIN_MAJOR).split('.')[0]);
  return major >= NO_DEFAULT_LEVEL_MAJOR ? undefined : DEFAULT_SOURCE_LEVEL;
}

function managedVersion(
  project: XmlElement,
  groupId: string | undefined,
  artifactId: string | undefined,
): string | undefined {
  const declared = childrenAt(project, 'dependencyManagement', 'dependencies', 'dependency').find(
    (dependency) =>
      textAt(dependency, 'groupId') === groupId && textAt(dependency, ARTIFACT_ID) === artifactId,
  );
  return declared === undefined ? undefined : textAt(declared, 'version');
}

function processorCoordinates(project: XmlElement, entry: XmlElement): string {
  const groupId = textAt(entry, 'groupId');
  const artifactId = textAt(entry, ARTIFACT_ID);
  const version = textAt(entry, 'version') ?? managedVersion(project, groupId, artifactId);
  if (version === undefined || version === '' || version.includes(PLACEHOLDER_OPEN)) {
    const found = version === undefined ? 'no <version> and none in dependencyManagement' : version;
    throw new Error(
      `maven-compiler-plugin's annotationProcessorPaths names ${String(groupId)}:${String(artifactId)} without a ` +
        `version the effective POM resolves (${found}). Give the path a <version>, or manage ` +
        'the artifact in dependencyManagement',
    );
  }
  const classifier = textAt(entry, 'classifier');
  return [groupId, artifactId, version, ...(classifier === undefined ? [] : [classifier])].join(
    ':',
  );
}

function processorPaths(
  project: XmlElement,
  configurations: readonly XmlElement[],
): string[] | undefined {
  const paths = configurations
    .map((configuration) => childAt(configuration, 'annotationProcessorPaths'))
    .find((element) => element !== undefined);
  return paths === undefined
    ? undefined
    : childrenNamed(paths, 'path').map((entry) => processorCoordinates(project, entry));
}

function settingOf(project: XmlElement, configurations: readonly XmlElement[]): Setting {
  return function setting(name: string, property: string): string | undefined {
    return [
      ...configurations.map((configuration) => textAt(configuration, name)),
      textAt(project, PROPERTIES, property),
    ].find((value) => value !== undefined && value !== '' && !value.includes(PLACEHOLDER_OPEN));
  };
}

function isArgument(argument: string | undefined): argument is string {
  return argument !== undefined && argument !== '';
}

function argumentsOf(configurations: readonly XmlElement[], setting: Setting): string[] {
  const listed = configurations
    .map((configuration) => childrenAt(configuration, 'compilerArgs', 'arg'))
    .find((args) => args.length > 0);
  const single = configurations
    .map((configuration) => textAt(configuration, 'compilerArgument'))
    .find((value) => value !== undefined);
  const preview = setting('enablePreview', 'maven.compiler.enablePreview') === 'true';
  const args = [
    ...(listed ?? []).map((argument) => argument.text?.trim()),
    ...(single ?? '').split(/\s+/u),
  ].filter(isArgument);
  return preview && !args.includes('--enable-preview') ? [...args, '--enable-preview'] : args;
}

function levelSetting(setting: Setting, test: boolean, name: string): string | undefined {
  const testName = `test${name.slice(0, 1).toUpperCase()}${name.slice(1)}`;
  return (
    (test ? setting(testName, `maven.compiler.${testName}`) : undefined) ??
    setting(name, `maven.compiler.${name}`)
  );
}

function levelOf(
  setting: Setting,
  test: boolean,
  pluginVersion: string | undefined,
): CompilerLevel {
  const configured = {
    release: levelSetting(setting, test, 'release'),
    source: levelSetting(setting, test, 'source'),
    target: levelSetting(setting, test, 'target'),
  };
  if (Object.values(configured).some((value) => value !== undefined)) {
    return configured;
  }
  const fallback = defaultLevel(pluginVersion);
  return { release: undefined, source: fallback, target: fallback };
}

function patternsAt(configurations: readonly XmlElement[], list: string, item: string): string[] {
  const element = configurations
    .map((configuration) => childAt(configuration, list))
    .find((found) => found !== undefined);
  return (element === undefined ? [] : childrenNamed(element, item))
    .map((entry) => entry.text?.trim())
    .filter(isArgument);
}

function sourcePatterns(configurations: readonly XmlElement[], test: boolean): SourcePatterns {
  return test
    ? {
        includes: patternsAt(configurations, 'testIncludes', 'testInclude'),
        excludes: patternsAt(configurations, 'testExcludes', 'testExclude'),
      }
    : {
        includes: patternsAt(configurations, 'includes', 'include'),
        excludes: patternsAt(configurations, 'excludes', 'exclude'),
      };
}

function isExtraCompile(execution: XmlElement): boolean {
  return (
    textAt(execution, 'id') !== 'default-compile' &&
    textAt(execution, 'phase') !== 'none' &&
    textAt(execution, CONFIGURATION, 'skipMain') !== 'true' &&
    childAt(execution, CONFIGURATION, 'compileSourceRoots') === undefined
  );
}

function extraCompiles(
  project: XmlElement,
  plugin: XmlElement | undefined,
  pluginVersion: string | undefined,
): ExtraCompile[] {
  return executionsWithGoal(plugin, 'compile')
    .filter(isExtraCompile)
    .map((execution) => {
      const configurations = [
        childAt(execution, CONFIGURATION),
        childAt(plugin, CONFIGURATION),
      ].filter((configuration) => configuration !== undefined);
      const setting = settingOf(project, configurations);
      return {
        id: textAt(execution, 'id') ?? 'default',
        ...levelOf(setting, false, pluginVersion),
        compilerArgs: argumentsOf(configurations, setting),
        sources: sourcePatterns(configurations, false),
        ...generatedField(project, configurations, 'generatedSourcesDirectory'),
      };
    });
}

function policyXml(repository: XmlElement, name: string): string {
  const enabled = textAt(repository, name, 'enabled');
  return enabled === undefined ? '' : `<${name}><enabled>${escapeXml(enabled)}</enabled></${name}>`;
}

function repositoryXml(repository: XmlElement, url: string): string {
  const layout = textAt(repository, 'layout');
  return [
    `<repository><id>${escapeXml(textAt(repository, 'id') ?? url)}</id><url>${escapeXml(url)}</url>`,
    layout === undefined ? '' : `<layout>${escapeXml(layout)}</layout>`,
    policyXml(repository, 'releases'),
    policyXml(repository, 'snapshots'),
    '</repository>',
  ].join('');
}

function processorRepositories(project: XmlElement): string[] {
  return childrenAt(project, 'repositories', 'repository').flatMap((repository) => {
    const url = textAt(repository, 'url');
    return url === undefined || url === '' || textAt(repository, 'id') === CENTRAL
      ? []
      : [repositoryXml(repository, url)];
  });
}

function repositoriesField(repositories: string[]): { readonly processorRepositories?: string[] } {
  return repositories.length === 0 ? {} : { processorRepositories: repositories };
}

function executionsField(executions: ExtraCompile[]): { readonly executions?: ExtraCompile[] } {
  return executions.length === 0 ? {} : { executions };
}

function patternsField(patterns: SourcePatterns): { readonly sources?: SourcePatterns } {
  return patterns.includes.length === 0 && patterns.excludes.length === 0
    ? {}
    : { sources: patterns };
}

function resolvedFolder(project: XmlElement, value: string): string | undefined {
  const resolved = value.replaceAll(/\$\{([^}]+)\}/gu, (match, name: string) => {
    const property = textAt(project, PROPERTIES, name)?.trim();
    return property === undefined || property.includes(PLACEHOLDER_OPEN) ? match : property;
  });
  return isArgument(resolved) && !resolved.includes(PLACEHOLDER_OPEN) ? resolved : undefined;
}

function generatedField(
  project: XmlElement,
  configurations: readonly XmlElement[],
  name: string,
): { readonly generatedSources?: string } {
  const folder = configurations
    .map((configuration) => textAt(configuration, name)?.trim())
    .map((value) => (value === undefined ? undefined : resolvedFolder(project, value)))
    .find((value) => value !== undefined);
  return folder === undefined ? {} : { generatedSources: folder };
}

export function compilerSettings(project: XmlElement): CompilerSettings {
  const plugin = compilerPlugin(project);
  const pluginVersion = textAt(plugin, 'version');
  const configurations = compilerConfigurations(plugin, 'default-compile');
  const setting = settingOf(project, configurations);
  const testConfigurations = compilerConfigurations(plugin, 'default-testCompile');
  const testSetting = settingOf(project, testConfigurations);
  return {
    ...levelOf(setting, false, pluginVersion),
    encoding:
      setting('encoding', 'maven.compiler.encoding') ??
      textAt(project, PROPERTIES, 'project.build.sourceEncoding'),
    compilerArgs: argumentsOf(configurations, setting),
    ...patternsField(sourcePatterns(configurations, false)),
    ...generatedField(project, configurations, 'generatedSourcesDirectory'),
    proc: setting('proc', 'maven.compiler.proc'),
    processorPaths: processorPaths(project, configurations),
    ...repositoriesField(processorRepositories(project)),
    test: {
      ...levelOf(testSetting, true, pluginVersion),
      compilerArgs: argumentsOf(testConfigurations, testSetting),
      ...patternsField(sourcePatterns(testConfigurations, true)),
      ...generatedField(project, testConfigurations, 'generatedTestSourcesDirectory'),
    },
    ...executionsField(extraCompiles(project, plugin, pluginVersion)),
  };
}

export function guardCompiler({
  release,
  source,
  target,
  encoding,
  compilerArgs,
}: CompilerSettings): GuardCompiler {
  return { release, source, target, encoding, args: compilerArgs };
}
