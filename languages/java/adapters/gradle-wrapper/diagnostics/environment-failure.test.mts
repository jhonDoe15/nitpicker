import { describe, expect, it } from 'vitest';
import { isExplainedError } from '../../../../../shared/messages/troubleshooting.mts';
import { gradleEnvironmentError, gradleSpawnFailure } from './environment-failure.mts';

const budget = { commandTimeoutMs: 15 * 60_000 };
const DISTRIBUTION = 'https://services.gradle.org/distributions/gradle-7.6.2-bin.zip';
const PKIX_CAUSE =
  'sun.security.provider.certpath.SunCertPathBuilderException: ' +
  'unable to find valid certification path to requested target';
const PKIX_MESSAGE = `PKIX path building failed: ${PKIX_CAUSE}`;
const TLS_TRACE = [
  `Exception in thread "main" javax.net.ssl.SSLHandshakeException: ${PKIX_MESSAGE}`,
  '\tat java.base/sun.security.ssl.Alert.createSSLException(Alert.java:131)',
  '\tat org.gradle.wrapper.Download.downloadInternal(Download.java:86)',
  '\tat org.gradle.wrapper.GradleWrapperMain.main(GradleWrapperMain.java:48)',
  `Caused by: sun.security.validator.ValidatorException: ${PKIX_MESSAGE}`,
  '\tat java.base/sun.security.validator.PKIXValidator.doBuild(PKIXValidator.java:443)',
  `Caused by: ${PKIX_CAUSE}`,
  '\t... 3 more',
].join('\n');
const FROM_HOST = 'Could not download the Gradle wrapper distribution from services.gradle.org: ';
const PKIX_SENTENCE = 'TLS certificate not trusted (PKIX). Check the proxy CA or trust store.';
const CHECK_NETWORK = 'Check the network and proxy settings.';

describe('gradleEnvironmentError', () => {
  it('names the host and the untrusted certificate when the wrapper cannot download', () => {
    const error = gradleEnvironmentError(`Downloading ${DISTRIBUTION}\n${TLS_TRACE}`);

    expect(error?.message).toBe(`${FROM_HOST}${PKIX_SENTENCE}`);
    expect(isExplainedError(error)).toBe(true);
  });

  it('reads a wrapper trace with Windows line endings the same way', () => {
    const output = `Downloading ${DISTRIBUTION}\n${TLS_TRACE}`.replace(/\n/gu, '\r\n');

    expect(gradleEnvironmentError(output)?.message).toBe(`${FROM_HOST}${PKIX_SENTENCE}`);
  });

  it('reads lone carriage returns as line ends', () => {
    const output = `Downloading ${DISTRIBUTION}\n${TLS_TRACE}`.replace(/\n/gu, '\r');

    expect(gradleEnvironmentError(output)?.message).toBe(`${FROM_HOST}${PKIX_SENTENCE}`);
  });

  it('names the host that does not resolve', () => {
    const error = gradleEnvironmentError(
      [
        `Downloading ${DISTRIBUTION}`,
        `Exception in thread "main" java.io.IOException: Downloading from ${DISTRIBUTION}`,
        '\tat org.gradle.wrapper.Download.downloadInternal(Download.java:86)',
        'Caused by: java.net.UnknownHostException: services.gradle.org',
        '\t... 2 more',
      ].join('\n'),
    );

    expect(error?.message).toBe(
      `${FROM_HOST}the host name does not resolve. Check the network, DNS and proxy settings.`,
    );
  });

  it.each([
    {
      name: 'names a connection that was refused or timed out, with what the JVM reported',
      lines: [
        `Downloading ${DISTRIBUTION}`,
        'Exception in thread "main" java.net.ConnectException: Connection timed out',
        '\tat java.base/sun.nio.ch.Net.connect(Native Method)',
        '\tat org.gradle.wrapper.Download.downloadInternal(Download.java:86)',
      ],
      message: `the connection failed (Connection timed out). ${CHECK_NETWORK}`,
    },
    {
      name: 'does not treat a PKIX text in a connection exception as a trust problem',
      lines: [
        `Downloading ${DISTRIBUTION}`,
        'Exception in thread "main" java.net.ConnectException: PKIX path building failed',
      ],
      message: `the connection failed (PKIX path building failed). ${CHECK_NETWORK}`,
    },
    {
      name: 'says the connection failed without a detail when the exception has no message',
      lines: [
        `Downloading ${DISTRIBUTION}`,
        'Exception in thread "main" java.net.ConnectException',
      ],
      message: `the connection failed. ${CHECK_NETWORK}`,
    },
    {
      name: 'drops control characters from the detail',
      lines: [
        `Downloading ${DISTRIBUTION}`,
        'Exception in thread "main" java.net.ConnectException: refused\u0007',
      ],
      message: `the connection failed (refused). ${CHECK_NETWORK}`,
    },
    {
      name: 'drops invisible format characters and a trailing period from the detail',
      lines: [
        `Downloading ${DISTRIBUTION}`,
        'Exception in thread "main" java.net.ConnectException: refused\u200Bnow.',
      ],
      message: `the connection failed (refusednow). ${CHECK_NETWORK}`,
    },
    {
      name: 'drops a whole colour sequence from the detail',
      lines: [
        `Downloading ${DISTRIBUTION}`,
        'Exception in thread "main" java.net.ConnectException: \u001B[31mrefused\u001B[0m',
      ],
      message: `the connection failed (refused). ${CHECK_NETWORK}`,
    },
    {
      name: 'names the status a server answered',
      lines: [
        'Exception in thread "main" java.io.IOException: Server returned HTTP response code: 503 ' +
          `for URL: ${DISTRIBUTION}`,
        '\tat org.gradle.wrapper.Download.downloadInternal(Download.java:86)',
      ],
      message:
        'the server answered HTTP 503. Rerun later, or check the network and proxy settings.',
    },
    {
      name: 'names a proxy that refuses the tunnel',
      lines: [
        `Downloading ${DISTRIBUTION}`,
        'Exception in thread "main" java.io.IOException: Unable to tunnel through proxy. ' +
          'Proxy returns "HTTP/1.1 502 Bad Gateway"',
      ],
      message:
        'the connection failed (Unable to tunnel through proxy. Proxy returns "HTTP/1.1 502 Bad Gateway"). ' +
        CHECK_NETWORK,
    },
    {
      name: 'caps a long detail',
      lines: [
        `Downloading ${DISTRIBUTION}`,
        `Exception in thread "main" java.net.ConnectException: ${'x'.repeat(300)}`,
      ],
      message: `the connection failed (${'x'.repeat(160)}). ${CHECK_NETWORK}`,
    },
    {
      name: 'takes the host from a Downloading from message when no Downloading line names one',
      lines: [
        `Exception in thread "main" java.io.IOException: Downloading from ${DISTRIBUTION}`,
        'Caused by: java.net.ConnectException: Connection refused',
      ],
      message: `the connection failed (Connection refused). ${CHECK_NETWORK}`,
    },
  ])('$name', ({ lines, message }) => {
    expect(gradleEnvironmentError(lines.join('\n'))?.message).toBe(`${FROM_HOST}${message}`);
  });

  it('names a socket timeout while the wrapper reads the distribution', () => {
    const error = gradleEnvironmentError(
      [
        `Downloading ${DISTRIBUTION}`,
        `Exception in thread "main" java.io.IOException: Downloading from ${DISTRIBUTION} failed: timeout`,
        '\tat org.gradle.wrapper.Download.downloadInternal(Download.java:86)',
        'Caused by: java.net.SocketTimeoutException: Read timed out',
      ].join('\n'),
    );

    expect(error?.message).toBe(
      `${FROM_HOST}the connection failed (Read timed out). Check the network and proxy settings.`,
    );
  });

  it('names an SSL error that does not concern trust', () => {
    const error = gradleEnvironmentError(
      [
        `Downloading ${DISTRIBUTION}`,
        'Exception in thread "main" javax.net.ssl.SSLException: Remote host terminated the handshake',
      ].join('\n'),
    );

    expect(error?.message).toBe(
      `${FROM_HOST}TLS handshake failed (Remote host terminated the handshake). ` +
        'Check the network and proxy settings.',
    );
  });

  it('finds the PKIX cause below a wrapper exception that names no trust problem itself', () => {
    const error = gradleEnvironmentError(
      [
        `Downloading ${DISTRIBUTION}`,
        'Exception in thread "main" javax.net.ssl.SSLHandshakeException: Remote host closed',
        `Caused by: sun.security.validator.ValidatorException: ${PKIX_MESSAGE}`,
      ].join('\n'),
    );

    expect(error?.message).toBe(`${FROM_HOST}${PKIX_SENTENCE}`);
  });

  it('names the host of a distribution URL with its port and without the credentials', () => {
    const error = gradleEnvironmentError(
      `Downloading https://ci:secret@mirror.example.com:8443/gradle-7.6.2-bin.zip\n${TLS_TRACE}`,
    );

    expect(error?.message).toBe(
      `Could not download the Gradle wrapper distribution from mirror.example.com:8443: ${PKIX_SENTENCE}`,
    );
  });

  it('omits the host when the output names no URL', () => {
    expect(gradleEnvironmentError(TLS_TRACE)?.message).toBe(
      `Could not download the Gradle wrapper distribution: ${PKIX_SENTENCE}`,
    );
  });

  it('omits the host when the URL cannot be parsed', () => {
    expect(gradleEnvironmentError(`Downloading https://[bad\n${TLS_TRACE}`)?.message).toBe(
      `Could not download the Gradle wrapper distribution: ${PKIX_SENTENCE}`,
    );
  });

  it('takes the host from the Downloading line, not from an earlier URL', () => {
    const output = [
      'See https://gradle.org/docs for the proxy setup',
      `Downloading ${DISTRIBUTION}`,
      TLS_TRACE,
    ].join('\n');

    expect(gradleEnvironmentError(output)?.message).toBe(`${FROM_HOST}${PKIX_SENTENCE}`);
  });

  it('omits a URL that is not on a download line', () => {
    const output = [
      'See https://gradle.org/docs (proxy setup)',
      'Exception in thread "main" java.net.ConnectException: Connection refused',
      '\tat org.gradle.wrapper.Download.downloadInternal(Download.java:86)',
    ].join('\n');

    expect(gradleEnvironmentError(output)?.message).toBe(
      'Could not download the Gradle wrapper distribution: the connection failed (Connection refused). Check the network and proxy settings.',
    );
  });

  it('names the Gradle version and the JDK it cannot run on, and says to set JAVA_HOME', () => {
    const error = gradleEnvironmentError(
      'Unsupported Java. Your build is currently configured to use Java 21 and Gradle 7.6.2.',
    );

    expect(error?.message).toBe(
      'Gradle 7.6.2 does not run on JDK 21. Set JAVA_HOME to a JDK this Gradle supports.',
    );
    expect(isExplainedError(error)).toBe(true);
  });

  it('accepts the incompatible wording with a line break after the first sentence', () => {
    const error = gradleEnvironmentError(
      'Unsupported Java. \nYour build is currently configured to use incompatible Java 8 and Gradle 9.0.0.',
    );

    expect(error?.message).toBe(
      'Gradle 9.0.0 does not run on JDK 8. Set JAVA_HOME to a JDK this Gradle supports.',
    );
  });

  it('still names the JDK when Gradle reports the message inside its failure block', () => {
    const error = gradleEnvironmentError(
      [
        'FAILURE: Build failed with an exception.',
        '',
        '* What went wrong:',
        'Unsupported Java. Your build is currently configured to use Java 21 and Gradle 7.6.2.',
      ].join('\n'),
    );

    expect(error?.message).toBe(
      'Gradle 7.6.2 does not run on JDK 21. Set JAVA_HOME to a JDK this Gradle supports.',
    );
  });

  it('leaves the sentence alone when it is only mentioned inside a line', () => {
    expect(
      gradleEnvironmentError(
        'build log: Unsupported Java. Your build is currently configured to use Java 21 and Gradle 7.6.2.',
      ),
    ).toBeUndefined();
  });

  it('leaves a build that ran and failed alone, even with a network error in its output', () => {
    const output = [
      'FAILURE: Build failed with an exception.',
      '',
      '* What went wrong:',
      "Execution failed for task ':test'.",
      '> There were failing tests.',
      '',
      'Exception in thread "main" java.net.ConnectException: Connection refused',
    ].join('\n');

    expect(gradleEnvironmentError(output)).toBeUndefined();
  });

  it('leaves a task failure without a FAILURE header alone', () => {
    const output = [
      '> Task :compileJava FAILED',
      'Exception in thread "main" java.net.ConnectException: Connection refused',
    ].join('\n');

    expect(gradleEnvironmentError(output)).toBeUndefined();
  });

  it('leaves a network exception outside the wrapper alone', () => {
    expect(
      gradleEnvironmentError(
        'Exception in thread "main" java.net.BindException: Address already in use',
      ),
    ).toBeUndefined();
  });

  it('leaves a network exception of a launcher that downloads nothing alone', () => {
    const output = [
      'Exception in thread "main" java.net.ConnectException: Connection refused',
      '\tat org.gradle.launcher.daemon.client.DaemonClient.execute(DaemonClient.java:12)',
      '\tat org.gradle.wrapper.GradleWrapperMain.main(GradleWrapperMain.java:48)',
    ].join('\n');

    expect(gradleEnvironmentError(output)).toBeUndefined();
  });

  it('leaves an error after the download is done alone', () => {
    const output = [
      'Downloading https://services.gradle.org/distributions/gradle-8.14.3-bin.zip',
      '',
      'Welcome to Gradle 8.14.3!',
      'Exception in thread "main" java.net.ConnectException: Connection refused',
    ].join('\n');

    expect(gradleEnvironmentError(output)).toBeUndefined();
  });

  it('leaves a bad distribution URL alone instead of blaming the network', () => {
    const output = [
      `Downloading ${DISTRIBUTION}`,
      'Exception in thread "main" java.net.MalformedURLException: no protocol: foo',
      '\tat org.gradle.wrapper.WrapperExecutor.<init>(WrapperExecutor.java:70)',
    ].join('\n');

    expect(gradleEnvironmentError(output)).toBeUndefined();
  });

  it('says the download failed when the wrapper names its download but no network cause', () => {
    const output = `Exception in thread "main" java.io.IOException: Downloading from ${DISTRIBUTION}`;

    expect(gradleEnvironmentError(output)?.message).toBe(
      `${FROM_HOST}the download failed. Check the network and proxy settings.`,
    );
  });

  it('leaves a compile error alone', () => {
    expect(
      gradleEnvironmentError('src/main/java/A.java:5: error: cannot find symbol'),
    ).toBeUndefined();
  });
});

const INIT_SCRIPT = '/tool/languages/java/gradle/nitpicker.init.gradle';
const BUG = "> BUG! exception in phase 'semantic analysis' in source unit '_BuildScript_' ";

function failedWith(...lines: readonly string[]): string {
  return ['FAILURE: Build failed with an exception.', '', '* What went wrong:', ...lines, ''].join(
    '\n',
  );
}

function scriptCache(folder: string): string {
  return `Could not open init generic class cache for initialization script '${INIT_SCRIPT}' (${folder}).`;
}

describe('gradleEnvironmentError on a class file version Gradle cannot read', () => {
  it.each([
    ['/home/ci/.gradle/caches/7.6.4/scripts/44eyt3pcdoax5aynncmq5yry9', '7.6.4'],
    [String.raw`C:\Users\ci\.gradle\caches\8.0-rc-1\scripts\44eyt3pcdoax5a`, '8.0-rc-1'],
  ])('names the Gradle version of the script cache %s and the JDK', (folder, version) => {
    const output = failedWith(scriptCache(folder), `${BUG}Unsupported class file major version 65`);
    const message = `Gradle ${version} does not run on JDK 21. Set JAVA_HOME to a JDK this Gradle supports.`;

    expect(gradleEnvironmentError(output)?.message).toBe(message);
    expect(gradleEnvironmentError(output.replaceAll('\n', '\r\n'))?.message).toBe(message);
  });

  it('names the JDK alone when the script failed to compile and no line has the version', () => {
    const error = gradleEnvironmentError(
      failedWith(
        `Could not compile initialization script '${INIT_SCRIPT}'.`,
        '> startup failed:',
        '  General error during semantic analysis: Unsupported class file major version 61',
        '  ',
        '  java.lang.IllegalArgumentException: Unsupported class file major version 61',
      ),
    );

    expect(error?.message).toBe(
      "The build's Gradle version does not run on JDK 17. Set JAVA_HOME to a JDK this Gradle supports.",
    );
    expect(isExplainedError(error)).toBe(true);
  });

  it.each([
    [
      'a task that reads a newer class file',
      ["Execution failed for task ':shadowJar'.", '> Unsupported class file major version 65'],
    ],
    [
      'a build script whose plugin has newer classes',
      [
        "Could not compile build file '/project/build.gradle'.",
        '> startup failed:',
        '  General error during conversion: Unsupported class file major version 65',
      ],
    ],
    [
      'another failure of the init script',
      [
        scriptCache('/home/ci/.gradle/caches/7.6.4/scripts/44e'),
        '> No space left on device',
        'Unsupported class file major version 65',
      ],
    ],
  ])('leaves %s alone', (_name, lines) => {
    expect(gradleEnvironmentError(failedWith(...lines))).toBeUndefined();
  });
});

describe('gradleSpawnFailure', () => {
  it('explains a timeout and names the setting that raises it, which is the whole fix', () => {
    const cause = Object.assign(new Error('spawnSync ./gradlew ETIMEDOUT'), { code: 'ETIMEDOUT' });

    const error = gradleSpawnFailure(cause, {
      command: './gradlew',
      budget,
      projectRoot: '/project',
    });

    expect(error.message).toBe(
      'Gradle did not finish in /project within 15 minutes and was stopped. ' +
        'Set NITPICKER_GRADLE_TIMEOUT_MINUTES to give each Gradle command more time',
    );
    expect(isExplainedError(error)).toBe(true);
    expect(error.cause).toBe(cause);
  });

  it('reports no minutes when the budget sets no command timeout', () => {
    const cause = Object.assign(new Error('spawnSync gradle ETIMEDOUT'), { code: 'ETIMEDOUT' });

    const error = gradleSpawnFailure(cause, { command: 'gradle', budget: {}, projectRoot: '/p' });

    expect(error.message).toBe(
      'Gradle did not finish in /p within 0 minutes and was stopped. ' +
        'Set NITPICKER_GRADLE_TIMEOUT_MINUTES to give each Gradle command more time',
    );
  });

  it('names the three ways to provide Gradle when the command is not found', () => {
    const cause = Object.assign(new Error('spawnSync gradle ENOENT'), { code: 'ENOENT' });

    const error = gradleSpawnFailure(cause, { command: 'gradle', budget, projectRoot: '/project' });

    expect(error.message).toBe(
      'gradle was not found. Add the Gradle wrapper (gradlew) to the project, ' +
        'put gradle on the PATH, or set NITPICKER_GRADLE',
    );
    expect(isExplainedError(error)).toBe(true);
    expect(error.cause).toBe(cause);
  });

  it('wraps a thrown value that is not an error', () => {
    const error = gradleSpawnFailure('spawn failed', {
      command: 'gradle',
      budget,
      projectRoot: '/project',
    });

    expect(error).toBeInstanceOf(Error);
    expect(error.message).toBe('spawn failed');
  });

  it('returns any other error as it is', () => {
    const cause = Object.assign(new Error('spawn EACCES'), { code: 'EACCES' });

    expect(gradleSpawnFailure(cause, { command: 'gradle', budget, projectRoot: '/project' })).toBe(
      cause,
    );
  });
});
