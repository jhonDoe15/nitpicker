import { describe, expect, it } from 'vitest';
import { textOf } from '../../../../../../shared/values/readers.mts';
import { callUntyped, findingsOf, type JavaFinding } from '../../../typed/java-values.mts';
import { pmdProcessingErrors } from './pmd-processing-errors.mts';

const context = { roots: ['/work/app'], sourceRoots: ['src/main/java'], projectRoot: '/work/app' };

function processingErrors(log: unknown, options: object): JavaFinding[] {
  return findingsOf(callUntyped(pmdProcessingErrors, log, options));
}

function notification(file: string | undefined, text: string): object {
  return {
    descriptor: { id: 'ProcessingError' },
    level: 'error',
    message: { text },
    locations:
      file === undefined
        ? []
        : [{ physicalLocation: { artifactLocation: { uri: `file:///work/app/${file}` } } }],
  };
}

function log(...notifications: readonly object[]): object {
  return {
    runs: [
      { invocations: [{ executionSuccessful: false, toolExecutionNotifications: notifications }] },
    ],
  };
}

describe('pmdProcessingErrors', () => {
  it('turns each processing error into a notice that names the file and the first line', () => {
    const findings = processingErrors(
      log(
        notification(
          'api/src/main/java/Role.java',
          'ContextedRuntimeException: java.lang.IllegalStateException: Disambiguation pass failed\nException Context:\n\t[1:Resolving type of Foo]',
        ),
      ),
      context,
    );

    expect(findings).toEqual([
      {
        tool: 'pmd',
        rule: 'processing-error',
        path: 'api/src/main/java/Role.java',
        identity:
          'processing-error:api/src/main/java/Role.java:ContextedRuntimeException: java.lang.IllegalStateException: Disambiguation pass failed',
        message:
          'PMD could not process this file, so it has no PMD findings: ContextedRuntimeException: java.lang.IllegalStateException: Disambiguation pass failed',
        classification: 'descriptive',
      },
    ]);
  });

  it('names the file in the cause by its project path, so the identity is the same in every checkout', () => {
    const findings = processingErrors(
      log(
        notification(
          'src/test/java/RoleTests.java',
          'ParseException: Parse exception in file \'/work/app/src/test/java/RoleTests.java\' at line 363, column 18: Encountered "(".',
        ),
      ),
      context,
    );

    expect(findings.map(({ identity, message }) => ({ identity, message }))).toEqual([
      {
        identity:
          'processing-error:src/test/java/RoleTests.java:ParseException: Parse exception in file \'src/test/java/RoleTests.java\' at line #, column #: Encountered "(".',
        message:
          'PMD could not process this file, so it has no PMD findings: ParseException: Parse exception in file \'src/test/java/RoleTests.java\' at line 363, column 18: Encountered "(".',
      },
    ]);
  });

  it('removes the root before shortening, and only where a path starts', () => {
    const padding = 'x'.repeat(225);
    const findings = processingErrors(
      log(
        notification('src/A.java', `Failed ${padding} in '/work/app/src/A.java' while parsing`),
        notification('src/B.java', "Cannot read '/mnt/work/app/src/B.java' or '/work/app2/B.java'"),
      ),
      { ...context, roots: ['/work/app', '/work'] },
    );

    expect(findings.map(({ message }) => message)).toEqual([
      `PMD could not process this file, so it has no PMD findings: Failed ${padding} in 'src...`,
      "PMD could not process this file, so it has no PMD findings: Cannot read '/mnt/work/app/src/B.java' or 'app2/B.java'",
    ]);
  });

  it('keeps an error with no file at the project root and drops repeats', () => {
    const findings = processingErrors(
      log(notification(undefined, 'bad ruleset'), notification(undefined, 'bad ruleset')),
      context,
    );

    expect(findings.map(({ path, message }) => [path, message])).toEqual([
      ['.', 'PMD could not process this file, so it has no PMD findings: bad ruleset'],
    ]);
  });

  it('keeps the same identity when the line and column in the cause move', () => {
    const identities = (line: number): string[] =>
      processingErrors(
        log(
          notification(
            'A.java',
            `ParseException: Parse error at line ${String(line)}, column ${String(line + 3)}`,
          ),
        ),
        context,
      ).map(({ identity }) => textOf(identity));

    expect(identities(26)).toEqual(identities(31));
  });

  it('keeps both notices when a colon in one path makes the identity texts equal', () => {
    const findings = processingErrors(
      log(notification('A.java:B', 'C'), notification('A.java', 'B:C')),
      context,
    );

    expect(findings.map(({ path }) => path)).toEqual(['A.java:B', 'A.java']);
  });

  it.each([{}, 'abc', [null], [{}], [42]])('survives malformed locations %j', (locations) => {
    const findings = processingErrors(
      log({ message: { text: 'bad' }, locations }, { message: 'not a record', locations: 5 }),
      context,
    );

    expect(findings.map(({ path, message }) => [path, message])).toEqual([
      ['.', 'PMD could not process this file, so it has no PMD findings: bad'],
      ['.', 'PMD could not process this file, so it has no PMD findings: no message'],
    ]);
  });

  it('reports nothing for a clean run or a log without invocations', () => {
    expect(processingErrors(log(), context)).toEqual([]);
    expect(processingErrors({ runs: [{ results: [] }] }, context)).toEqual([]);
    expect(processingErrors({ runs: [] }, context)).toEqual([]);
  });

  it('leaves a rule that crashed on a file to the rule-crash note the PMD log gives', () => {
    const crash = log(
      notification(
        'A.java',
        'ContextedRuntimeException: java.lang.NullPointerException: type is null\nException Context:\n\t[1:Rule applied on node=!debug only! [MethodDeclaration:1:16]void bad() {}]',
      ),
    );
    const logged = (files: readonly string[]) =>
      processingErrors(crash, { ...context, loggedCrashFiles: new Set(files) }).map(
        ({ path: file }) => file,
      );

    expect([logged(['/work/app/A.java']), logged(['/work/app/B.java']), logged([])]).toEqual([
      [],
      ['A.java'],
      ['A.java'],
    ]);
  });
});

describe('a logged rule crash notified by a project-relative path', () => {
  it('is left to the crash note', () => {
    const crashed = {
      message: { text: 'Rule applied on node ASTName' },
      locations: [{ physicalLocation: { artifactLocation: { uri: 'src/A.java' } } }],
    };
    const loggedCrashFiles = new Set(['/work/app/src/A.java']);

    expect(processingErrors(log(crashed), { ...context, loggedCrashFiles })).toEqual([]);
  });
});
