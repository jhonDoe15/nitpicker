import { explainedError } from '../../../../../shared/messages/troubleshooting.mts';
import { asError, fieldOf, optionalText, textOf } from '../../../../../shared/values/readers.mts';
import type { JavaBudget } from '../../typed/java-run-options.mts';
import { LINE_BREAK, wrapperDownloadMessage } from './download/wrapper-download.mts';

type SpawnContext = {
  readonly command: string;
  readonly budget: JavaBudget;
  readonly projectRoot: string;
};

const MINUTE_MS = 60_000;
const BUILD_STARTED = /^(?:FAILURE: |Welcome to Gradle |> Task |BUILD (?:FAILED|SUCCESSFUL))/u;
const DOWNLOAD_FRAME = /^[ \t]+at org\.gradle\.wrapper\.Download\./mu;
const UNSUPPORTED_JAVA = new RegExp(
  String.raw`^[ \t]*(?:> )?Unsupported Java\.\s+Your build is currently configured to use ` +
    String.raw`(?:incompatible )?Java (?<java>\d+(?:\.\d+)*) and Gradle (?<gradle>\d+(?:\.\d+)*)`,
  'mu',
);
const UNSUPPORTED_CLASS_VERSION = new RegExp(
  String.raw`nitpicker\.init\.gradle'(?: \([^\r\n]*[\\/]caches[\\/](?<gradle>\d[\w.-]*)[\\/]scripts[\\/][^\r\n]*\))?\.\r?\n` +
    String.raw`> (?:BUG! [^\r\n]*|startup failed:\r?\n[ \t]*General error [^\r\n]*)` +
    String.raw`\bUnsupported class file major version (?<major>\d+)[ \t]*\r?$`,
  'mu',
);
const CLASS_VERSION_OF_JDK_0 = 44;

export function gradleSpawnFailure(
  error: unknown,
  { command, budget, projectRoot }: SpawnContext,
): Error {
  const code = fieldOf(error, 'code');
  if (code === 'ETIMEDOUT') {
    return explainedError(
      `Gradle did not finish in ${projectRoot} within ${String((budget.commandTimeoutMs ?? 0) / MINUTE_MS)} minutes and was stopped. ` +
        'Set NITPICKER_GRADLE_TIMEOUT_MINUTES to give each Gradle command more time',
      { cause: error },
    );
  }
  if (code === 'ENOENT') {
    return explainedError(
      `${command} was not found. Add the Gradle wrapper (gradlew) to the project, put gradle on the PATH, or set NITPICKER_GRADLE`,
      { cause: error },
    );
  }
  return asError(error);
}

export function gradleEnvironmentError(output: string): Error | undefined {
  const message = environmentMessage(output);
  return message === undefined ? undefined : explainedError(message);
}

function environmentMessage(output: string): string | undefined {
  const unsupported = unsupportedJavaMessage(output) ?? unsupportedClassVersionMessage(output);
  if (unsupported !== undefined) {
    return unsupported;
  }
  const lines = output.split(LINE_BREAK);
  return lines.some((line) => BUILD_STARTED.test(line))
    ? undefined
    : wrapperDownloadMessage(output, { build: 'Gradle', frame: DOWNLOAD_FRAME });
}

function unsupportedJavaMessage(output: string): string | undefined {
  const groups = UNSUPPORTED_JAVA.exec(output)?.groups;
  if (groups === undefined) {
    return undefined;
  }
  return jdkMessage(`Gradle ${textOf(groups['gradle'])}`, textOf(groups['java']));
}

function unsupportedClassVersionMessage(output: string): string | undefined {
  const groups = UNSUPPORTED_CLASS_VERSION.exec(output)?.groups;
  if (groups === undefined) {
    return undefined;
  }
  const gradle = optionalText(groups['gradle']);
  return jdkMessage(
    gradle === undefined ? "The build's Gradle version" : `Gradle ${gradle}`,
    String(Number(groups['major']) - CLASS_VERSION_OF_JDK_0),
  );
}

function jdkMessage(gradle: string, java: string): string {
  return `${gradle} does not run on JDK ${java}. Set JAVA_HOME to a JDK this Gradle supports.`;
}
