import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { explainedError } from '../../../../../shared/messages/troubleshooting.mts';
import {
  featureJdks,
  featureVersion,
  installedJdks,
} from '../../../maven/errorprone/jdk-probe.mts';
import { javaCommand } from '../../../maven/programs/java-command.mts';
import { probeJava } from '../../../maven/programs/probe/java-probe-cache.mts';
import type { JavaEnvironment, JavaSpawn } from '../../typed/java-values.mts';

type ToolJavaRequest = {
  readonly java?: string | undefined;
  readonly environment?: JavaEnvironment | undefined;
  readonly spawn?: JavaSpawn | undefined;
};

export const PATTERN_SWITCH_JDK = 21;

const JAVA = 'java';
const JAVAC_VERSION = /^javac (?:1\.)?(\d+)/mu;
const SEARCHED =
  'JAVA_HOME, the JAVA_HOME_<N>_X64 variables, ~/.m2/toolchains.xml, SDKMAN, ~/.gradle/jdks, ' +
  '/usr/lib/jvm or /Library/Java/JavaVirtualMachines';

export function javacBeside(java: string | undefined): string {
  if (java === undefined) {
    return javaCommand('javac');
  }
  const { dir, ext } = path.parse(java);
  return path.join(dir, `javac${ext}`);
}

function versionOutput(command: string, spawn: JavaSpawn): string {
  const result = probeJava(command, ['-version'], spawn);
  return `${result.stderr}${result.stdout}`;
}

function javacFeature(javac: string, spawn: JavaSpawn): number | undefined {
  const match = JAVAC_VERSION.exec(versionOutput(javac, spawn));
  return match === null ? undefined : Number(match[1]);
}

function fitsTool(java: string, feature: number | undefined, spawn: JavaSpawn): boolean {
  return (
    feature !== undefined &&
    feature >= PATTERN_SWITCH_JDK &&
    (javacFeature(javacBeside(java), spawn) ?? 0) >= PATTERN_SWITCH_JDK
  );
}

function runningText(java: string, feature: number | undefined): string {
  return feature === undefined ? `${java} reports no version` : `${java} is JDK ${String(feature)}`;
}

export function toolJava({
  java,
  environment = {},
  spawn = spawnSync,
}: ToolJavaRequest = {}): string {
  const parser = java === undefined || java === '' ? javaCommand(JAVA) : java;
  const parserFeature = featureVersion(versionOutput(parser, spawn));
  if (fitsTool(parser, parserFeature, spawn)) {
    return parser;
  }
  const defaultJava = javaCommand(JAVA);
  if (
    defaultJava !== parser &&
    fitsTool(defaultJava, featureVersion(versionOutput(defaultJava, spawn)), spawn)
  ) {
    return defaultJava;
  }
  const found = featureJdks(installedJdks({ spawn, environment }))
    .filter((jdk) => jdk.feature >= PATTERN_SWITCH_JDK)
    .toSorted((left, right) => left.feature - right.feature)
    .find((jdk) => fitsTool(jdk.java, jdk.feature, spawn));
  if (found === undefined) {
    throw explainedError(
      `DesignFacts needs a JDK ${String(PATTERN_SWITCH_JDK)} or newer with a javac to compile and run, ` +
        `and ${runningText(parser, parserFeature)}. nitpicker found no such JDK in ${SEARCHED}. ` +
        'Install one there, or set JAVA_HOME to it',
    );
  }
  return found.java;
}
