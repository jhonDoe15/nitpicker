import { explainedError } from '../../../../../shared/messages/troubleshooting.mts';
import { fieldOf, optionalText, textOf } from '../../../../../shared/values/readers.mts';
import type { JavaBudget } from '../../typed/java-run-options.mts';

type SpawnContext = {
  readonly command: string;
  readonly budget: JavaBudget;
  readonly projectRoot: string;
};
type Thrown = { readonly type: string; readonly message: string };

const MINUTE_MS = 60_000;
const MAX_DETAIL = 160;
const LINE_BREAK = /\r\n|[\n\r\u2028\u2029]/u;
const UNCAUGHT = /^Exception in thread "main" (?<type>[\w$.]+)(?:: (?<message>.*))?$/u;
const CAUSE = /^\s*Caused by: (?<type>[\w$.]+)(?:: (?<message>.*))?$/u;
const BUILD_STARTED = /^(?:FAILURE: |> Task |BUILD (?:FAILED|SUCCESSFUL))/u;
const WRAPPER_FRAME = /^\s+at org\.gradle\.wrapper\./mu;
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
const PKIX = /PKIX path building failed|unable to find valid certification path/u;
const TLS_TYPE = /^(?:javax\.net\.ssl\.|sun\.security\.)/u;
const DOWNLOAD_LINE = /^Downloading (?:from )?(?<url>https?:\/\/[^\s'"]+)/mu;
const DOWNLOAD_FROM_URL = /Downloading from (?<url>https?:\/\/[^\s'"]+)/u;
const TRAILING_PUNCTUATION = /[).,;:]+$/u;
const FORMAT_OR_CONTROL = /[\p{Cc}\p{Cf}]/gu;
const TRAILING_DOTS = /\.+$/u;
const PKIX_REASON = 'TLS certificate not trusted (PKIX). Check the proxy CA or trust store.';
const CHECK_NETWORK = 'Check the network and proxy settings.';
const DOWNLOAD_FROM = 'Downloading from ';
const UNKNOWN_HOST = 'java.net.UnknownHostException';
const CONNECTION_TYPES = new Set([
  'java.net.ConnectException',
  'java.net.NoRouteToHostException',
  'java.net.PortUnreachableException',
  'java.net.SocketException',
  'java.net.SocketTimeoutException',
]);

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
  return error instanceof Error ? error : new Error(String(error));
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
    : downloadMessage(output, lines);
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

function downloadMessage(output: string, lines: readonly string[]): string | undefined {
  const start = lines.findIndex((line) => UNCAUGHT.test(line));
  if (start < 0) {
    return undefined;
  }
  const thrown = thrownBy(lines.slice(start));
  const downloading =
    DOWNLOAD_LINE.test(output) ||
    WRAPPER_FRAME.test(output) ||
    thrown[0]?.message.startsWith(DOWNLOAD_FROM) === true;
  const reason = downloading ? reasonOf(thrown) : undefined;
  if (reason === undefined) {
    return undefined;
  }
  const host = hostOf(output);
  const source = host === undefined ? '' : ` from ${host}`;
  return `Could not download the Gradle wrapper distribution${source}: ${reason}`;
}

function thrownBy(lines: readonly string[]): Thrown[] {
  return lines.flatMap((line) => {
    const groups = (UNCAUGHT.exec(line) ?? CAUSE.exec(line))?.groups;
    return groups === undefined
      ? []
      : [{ type: textOf(groups['type']), message: groups['message'] ?? '' }];
  });
}

function reasonOf(thrown: readonly Thrown[]): string | undefined {
  const text = thrown.map(({ type, message }) => `${type}: ${message}`).join('\n');
  if (thrown.some(({ type }) => TLS_TYPE.test(type)) && PKIX.test(text)) {
    return PKIX_REASON;
  }
  const network = thrown.map(networkReason).find((reason) => reason !== undefined);
  if (network !== undefined) {
    return network;
  }
  return thrown[0]?.message.startsWith(DOWNLOAD_FROM) === true
    ? `the download failed. ${CHECK_NETWORK}`
    : undefined;
}

function networkReason({ type, message }: Thrown): string | undefined {
  if (type === UNKNOWN_HOST) {
    return 'the host name does not resolve. Check the network, DNS and proxy settings.';
  }
  if (type.startsWith('javax.net.ssl.')) {
    return `TLS handshake failed${detailOf(message)}. ${CHECK_NETWORK}`;
  }
  if (CONNECTION_TYPES.has(type)) {
    return `the connection failed${detailOf(message)}. ${CHECK_NETWORK}`;
  }
  return undefined;
}

function hostOf(output: string): string | undefined {
  const link =
    DOWNLOAD_LINE.exec(output)?.groups?.['url'] ?? DOWNLOAD_FROM_URL.exec(output)?.groups?.['url'];
  if (link === undefined) {
    return undefined;
  }
  const url = link.replace(TRAILING_PUNCTUATION, '');
  return URL.canParse(url) ? new URL(url).host : undefined;
}

function detailOf(message: string): string {
  const cleaned = message.replace(FORMAT_OR_CONTROL, '').trim().replace(TRAILING_DOTS, '');
  const text = Array.from(cleaned).slice(0, MAX_DETAIL).join('');
  return text === '' ? '' : ` (${text})`;
}
