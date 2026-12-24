import { stripVTControlCharacters } from 'node:util';
import { textOf } from '../../../../../../shared/values/readers.mts';

type Thrown = { readonly type: string; readonly message: string };
type WrapperRun = {
  readonly build: 'Gradle' | 'Maven';
  readonly frame: RegExp;
  readonly configuredUrl?: string | undefined;
};

export const LINE_BREAK = /\r\n|[\n\r\u2028\u2029]/u;
const MAX_DETAIL = 160;
const UNCAUGHT = /^Exception in thread "main" (?<type>[\w$.]+)(?:: (?<message>.*))?$/u;
const CAUSE = /^\s*Caused by: (?<type>[\w$.]+)(?:: (?<message>.*))?$/u;
const PKIX = /PKIX path building failed|unable to find valid certification path/u;
const TLS_TYPE = /^(?:javax\.net\.ssl\.|sun\.security\.)/u;
const DOWNLOAD_LINE = /^Downloading (?:from )?(?<url>https?:\/\/[^\s'"]+)/mu;
const URL_ANNOUNCEMENTS = [
  DOWNLOAD_LINE,
  /Downloading from (?<url>https?:\/\/[^\s'"]+)/u,
  /Server returned HTTP response code: \d+ for URL: (?<url>https?:\/\/[^\s'"]+)/u,
];
const HTTP_STATUS = /^Server returned HTTP response code: (?<status>\d+) for URL: /u;
const PROXY_REFUSAL = /^Unable to tunnel through proxy\./u;
const TRAILING_PUNCTUATION = /[).,;:]+$/u;
const FORMAT_OR_CONTROL = /[\p{Cc}\p{Cf}]/gu;
const TRAILING_DOTS = /\.+$/u;
const PKIX_REASON = 'TLS certificate not trusted (PKIX). Check the proxy CA or trust store.';
export const CHECK_NETWORK = 'Check the network and proxy settings.';
const DOWNLOAD_FROM = 'Downloading from ';
const IO_EXCEPTION = 'java.io.IOException';
const UNKNOWN_HOST = 'java.net.UnknownHostException';
const CONNECTION_TYPES = new Set([
  'java.net.ConnectException',
  'java.net.NoRouteToHostException',
  'java.net.PortUnreachableException',
  'java.net.SocketException',
  'java.net.SocketTimeoutException',
]);

export function wrapperDownloadMessage(
  output: string,
  { build, frame, configuredUrl }: WrapperRun,
): string | undefined {
  const lines = output.split(LINE_BREAK);
  const start = lines.findIndex((line) => UNCAUGHT.test(line));
  if (start < 0) {
    return undefined;
  }
  const thrown = thrownBy(lines.slice(start));
  const downloading =
    [DOWNLOAD_LINE, frame].some((sign) => sign.test(output)) || namesDownload(thrown);
  const reason = downloading ? reasonOf(thrown) : undefined;
  return reason === undefined
    ? undefined
    : couldNotDownload(build, { url: announcedUrl(output) ?? configuredUrl, reason });
}

function namesDownload([first]: readonly Thrown[]): boolean {
  return first?.message.startsWith(DOWNLOAD_FROM) === true;
}

export function couldNotDownload(
  build: WrapperRun['build'],
  { url, reason }: { readonly url: string | undefined; readonly reason: string },
): string {
  const host = url === undefined ? undefined : hostOf(url);
  const source = host === undefined ? '' : ` from ${host}`;
  return `Could not download the ${build} wrapper distribution${source}: ${reason}`;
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
  return namesDownload(thrown) ? `the download failed. ${CHECK_NETWORK}` : undefined;
}

function networkReason({ type, message }: Thrown): string | undefined {
  if (type === UNKNOWN_HOST) {
    return 'the host name does not resolve. Check the network, DNS and proxy settings.';
  }
  if (type.startsWith('javax.net.ssl.')) {
    return `TLS handshake failed${detailOf(message)}. ${CHECK_NETWORK}`;
  }
  if (CONNECTION_TYPES.has(type)) {
    return connectionFailed(message);
  }
  return type === IO_EXCEPTION ? answerReason(message) : undefined;
}

function connectionFailed(message: string): string {
  return `the connection failed${detailOf(message)}. ${CHECK_NETWORK}`;
}

function answerReason(message: string): string | undefined {
  if (PROXY_REFUSAL.test(message)) {
    return connectionFailed(message);
  }
  const status = HTTP_STATUS.exec(message)?.groups?.['status'];
  return status === undefined
    ? undefined
    : `the server answered HTTP ${status}. Rerun later, or check the network and proxy settings.`;
}

function announcedUrl(output: string): string | undefined {
  return URL_ANNOUNCEMENTS.map((pattern) => pattern.exec(output)?.groups?.['url']).find(
    (url) => url !== undefined,
  );
}

function hostOf(link: string): string | undefined {
  const url = link.replace(TRAILING_PUNCTUATION, '');
  return URL.canParse(url) ? new URL(url).host : undefined;
}

function detailOf(message: string): string {
  const cleaned = stripVTControlCharacters(message)
    .replace(FORMAT_OR_CONTROL, '')
    .trim()
    .replace(TRAILING_DOTS, '');
  const text = Array.from(cleaned).slice(0, MAX_DETAIL).join('');
  return text === '' ? '' : ` (${text})`;
}
