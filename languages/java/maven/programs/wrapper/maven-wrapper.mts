import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../../../../../shared/filesystem.mts';
import {
  CHECK_NETWORK,
  couldNotDownload,
  LINE_BREAK,
  wrapperDownloadMessage,
} from '../../../adapters/gradle-wrapper/diagnostics/download/wrapper-download.mts';

const PINNED_MAVEN = /^distributionUrl=.*apache-maven-([\d.]+(?:-[\w.]+)?)-bin\./mu;
const DISTRIBUTION_URL = /^distributionUrl=(?<url>\S+)/mu;
const BUILD_STARTED = /(?:^|\s)\[(?:INFO|WARNING|ERROR)\]\s/u;
const SCRIPT_FETCH = /^(?:wget|curl): Failed to fetch (?<url>\S+)$/mu;
const DOWNLOAD_FRAME =
  /^[ \t]+at (?:org\.apache\.maven\.wrapper\.\w*Downloader|Downloader)\.[\w$]+\(/mu;
const NO_WRAPPER_JAR =
  /^Error: Could not find or load main class org\.apache\.maven\.wrapper\.MavenWrapperMain$/mu;
const NO_WRAPPER_JAR_MESSAGE =
  'mvnw could not start: .mvn/wrapper/maven-wrapper.jar is missing or broken, and mvnw names no ' +
  `cause when it cannot download that file. ${CHECK_NETWORK}`;

function wrapperProperties(projectRoot: string): string {
  const properties = ancestorDirectories(projectRoot)
    .map((folder) => path.join(folder, '.mvn', 'wrapper', 'maven-wrapper.properties'))
    .find((file) => existsSync(file));
  return properties === undefined ? '' : readFileSync(properties, 'utf8');
}

export function pinnedMavenVersion(projectRoot: string): string | undefined {
  return PINNED_MAVEN.exec(wrapperProperties(projectRoot))?.[1];
}

function distributionUrl(
  projectRoot: string,
  environment: Readonly<Record<string, string | undefined>>,
): string | undefined {
  const mirror = environment['MVNW_REPOURL'] ?? '';
  return mirror === ''
    ? DISTRIBUTION_URL.exec(wrapperProperties(projectRoot))?.groups?.['url']?.replaceAll('\\', '')
    : mirror;
}

export function mavenWrapperFailure(
  output: string,
  projectRoot: string,
  environment: Readonly<Record<string, string | undefined>> = process.env,
): string | undefined {
  if (output.split(LINE_BREAK).some((line) => BUILD_STARTED.test(line))) {
    return undefined;
  }
  const fetched = SCRIPT_FETCH.exec(output)?.groups?.['url'];
  if (fetched !== undefined) {
    return couldNotDownload('Maven', {
      url: fetched,
      reason: 'the download failed. Check the network and proxy settings, and that the URL exists.',
    });
  }
  return NO_WRAPPER_JAR.test(output)
    ? NO_WRAPPER_JAR_MESSAGE
    : wrapperDownloadMessage(output, {
        build: 'Maven',
        frame: DOWNLOAD_FRAME,
        configuredUrl: distributionUrl(projectRoot, environment),
      });
}
