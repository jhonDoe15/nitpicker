import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { isExplainedError } from '../../../../../shared/messages/troubleshooting.mts';
import { spawnResult } from '../../../adapters/test-support/spawn-result.mts';
import { runMaven } from '../../maven-command.mts';
import { mavenWrapperFailure } from './maven-wrapper.mts';

const projectWith = useTempProjects('nitpicker-maven-wrapper-');
const ZIP = 'org/apache/maven/apache-maven/3.9.8/apache-maven-3.9.8-bin.zip';
const URL_LINE = `https://repo.example.org/maven2/${ZIP}`;
const FROM_HOST = 'Could not download the Maven wrapper distribution from repo.example.org: ';
const CHECK_NETWORK = 'Check the network and proxy settings.';
const FRAMES = [
  '\tat java.base/sun.nio.ch.NioSocketImpl.connect(NioSocketImpl.java:567)',
  '\tat org.apache.maven.wrapper.DefaultDownloader.downloadInternal(DefaultDownloader.java:100)',
  '\tat org.apache.maven.wrapper.MavenWrapperMain.main(MavenWrapperMain.java:73)',
];

function wrapped(url = URL_LINE): string {
  return projectWith({
    [path.join('.mvn', 'wrapper', 'maven-wrapper.properties')]: `distributionUrl=${url}\n`,
  });
}

function failure(...lines: readonly string[]): string | undefined {
  return mavenWrapperFailure(lines.join('\n'), wrapped(), {});
}

describe('mavenWrapperFailure', () => {
  it.each(['wget', 'curl'])('names the host the mvnw script could not reach with %s', (tool) => {
    expect(failure('', `${tool}: Failed to fetch https://ci:secret@repo.example.org/${ZIP}`)).toBe(
      `${FROM_HOST}the download failed. Check the network and proxy settings, and that the URL exists.`,
    );
  });

  it.each([
    [
      'java.net.UnknownHostException: repo.example.org',
      'the host name does not resolve. Check the network, DNS and proxy settings.',
    ],
    [
      'java.net.ConnectException: Connection refused',
      `the connection failed (Connection refused). ${CHECK_NETWORK}`,
    ],
    [
      'java.io.IOException: Unable to tunnel through proxy. Proxy returns "HTTP/1.1 502 Bad Gateway"',
      `the connection failed (Unable to tunnel through proxy. Proxy returns "HTTP/1.1 502 Bad Gateway"). ${CHECK_NETWORK}`,
    ],
    [
      `java.io.IOException: Server returned HTTP response code: 429 for URL: ${URL_LINE}`,
      'the server answered HTTP 429. Rerun later, or check the network and proxy settings.',
    ],
  ])('reads %s of the wrapper jar', (thrown, reason) => {
    expect(failure(`Exception in thread "main" ${thrown}`, ...FRAMES)).toBe(
      `${FROM_HOST}${reason}`,
    );
  });

  it('reads the Java download of the mvnw script', () => {
    expect(
      failure(
        'Exception in thread "main" java.net.ConnectException: Connection refused',
        '\tat Downloader.main(Downloader.java:10)',
        'failed to unzip',
      ),
    ).toBe(`${FROM_HOST}the connection failed (Connection refused). ${CHECK_NETWORK}`);
  });

  it('names the host of MVNW_REPOURL when it is set, and none without a wrapper', () => {
    const output = [
      'Exception in thread "main" java.net.ConnectException: Connection refused',
      ...FRAMES,
    ].join('\n');
    const reason = `the connection failed (Connection refused). ${CHECK_NETWORK}`;

    expect(
      mavenWrapperFailure(output, wrapped(), { MVNW_REPOURL: 'https://mirror.example.org/m2' }),
    ).toBe(`Could not download the Maven wrapper distribution from mirror.example.org: ${reason}`);
    expect(mavenWrapperFailure(output, projectWith({}), {})).toBe(
      `Could not download the Maven wrapper distribution: ${reason}`,
    );
  });

  it('reads an escaped distribution URL', () => {
    expect(
      mavenWrapperFailure(
        ['Exception in thread "main" java.net.ConnectException', ...FRAMES].join('\n'),
        wrapped(String.raw`https\://repo.example.org/${ZIP}`),
        {},
      ),
    ).toBe(`${FROM_HOST}the connection failed. ${CHECK_NETWORK}`);
  });

  it('says what is missing when mvnw has no wrapper jar and could not download one', () => {
    expect(
      failure(
        'Error: Could not find or load main class org.apache.maven.wrapper.MavenWrapperMain',
        'Caused by: java.lang.ClassNotFoundException: org.apache.maven.wrapper.MavenWrapperMain',
      ),
    ).toBe(
      'mvnw could not start: .mvn/wrapper/maven-wrapper.jar is missing or broken, and mvnw names ' +
        `no cause when it cannot download that file. ${CHECK_NETWORK}`,
    );
  });

  it('leaves a build that started alone, whatever its output holds', () => {
    expect(
      failure('[INFO] Scanning for projects...', `curl: Failed to fetch ${URL_LINE}`),
    ).toBeUndefined();
  });

  it('leaves a build whose log lines start with the time alone', () => {
    expect(
      failure('12:00:01,123 [INFO] Scanning...', `curl: Failed to fetch ${URL_LINE}`),
    ).toBeUndefined();
  });

  it('leaves a distribution URL that does not exist alone', () => {
    expect(
      failure(`Exception in thread "main" java.io.FileNotFoundException: ${URL_LINE}`, ...FRAMES),
    ).toBeUndefined();
  });
});

describe('runMaven with a wrapper that cannot download Maven', () => {
  it('throws the explained failure in place of the Maven output', () => {
    const projectRoot = wrapped();
    const run = () =>
      runMaven({
        projectRoot,
        maven: 'mvn',
        args: ['test'],
        spawn: () => spawnResult({ status: 1, stderr: `wget: Failed to fetch ${URL_LINE}\n` }),
      });
    let thrown: unknown;
    try {
      run();
    } catch (error) {
      thrown = error;
    }

    expect(run).toThrow(FROM_HOST);
    expect(isExplainedError(thrown)).toBe(true);
  });
});
