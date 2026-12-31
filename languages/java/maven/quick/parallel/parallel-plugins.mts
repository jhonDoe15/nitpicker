import { type XmlElement } from '../../../../../shared/ingest/report-records.mts';
import { executionsOf, goalsOf, pluginsOf, textAt } from '../../configuration/pom-elements.mts';

const PLAIN_PACKAGINGS = new Set(['jar', 'war', 'pom']);
const PHASES_AFTER_TEST = new Set([
  'prepare-package',
  'package',
  'pre-integration-test',
  'integration-test',
  'post-integration-test',
  'verify',
  'install',
  'deploy',
  'pre-clean',
  'clean',
  'post-clean',
  'pre-site',
  'site',
  'post-site',
  'site-deploy',
  'none',
]);
const MAVEN_PLUGIN_NAMES = [
  'checkstyle',
  'compiler',
  'dependency',
  'enforcer',
  'failsafe',
  'jar',
  'pmd',
  'remote-resources',
  'resources',
  'source',
  'surefire',
];
const PARALLEL_PLUGINS = new Set([
  ...MAVEN_PLUGIN_NAMES.map((name) => `org.apache.maven.plugins:maven-${name}-plugin`),
  'com.diffplug.spotless:spotless-maven-plugin',
  'com.github.spotbugs:spotbugs-maven-plugin',
  'com.spotify.fmt:fmt-maven-plugin',
  'io.github.git-commit-id:git-commit-id-maven-plugin',
  'io.spring.javaformat:spring-javaformat-maven-plugin',
  'net.revelc.code.formatter:formatter-maven-plugin',
  'org.antlr:antlr4-maven-plugin',
  'org.codehaus.mojo:animal-sniffer-maven-plugin',
  'org.codehaus.mojo:build-helper-maven-plugin',
  'org.codehaus.mojo:buildnumber-maven-plugin',
  'org.codehaus.mojo:flatten-maven-plugin',
  'org.jacoco:jacoco-maven-plugin',
  'org.jetbrains.kotlin:kotlin-maven-plugin',
  'org.openapitools:openapi-generator-maven-plugin',
  'org.springframework.boot:spring-boot-maven-plugin',
  'org.xolstice.maven.plugins:protobuf-maven-plugin',
]);
const SEQUENTIAL_GOALS = new Set<string | undefined>(['kapt', 'test-kapt']);

export function runsByTest(execution: XmlElement): boolean {
  return !PHASES_AFTER_TEST.has(textAt(execution, 'phase') ?? '');
}

function isParallelPlugin([name, plugin]: readonly [string, XmlElement]): boolean {
  const executions = executionsOf(plugin).filter(runsByTest);
  if (PARALLEL_PLUGINS.has(name)) {
    return !executions.flatMap(goalsOf).some((goal) => SEQUENTIAL_GOALS.has(goal));
  }
  return executions.length === 0 && textAt(plugin, 'extensions') !== 'true';
}

export function hasParallelPlugins(project: XmlElement, packaging: string): boolean {
  return PLAIN_PACKAGINGS.has(packaging) && [...pluginsOf(project)].every(isParallelPlugin);
}
