import { mkdirSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { errorProneFindings, readErrorProneFindings } from './java-errorprone.mts';

type DiagnosticsOf = (root: string) => readonly unknown[];

const { temporaryRoot } = useGitFixtures();

function reportRootWith(diagnostics?: DiagnosticsOf): { projectRoot: string; reportRoot: string } {
  const projectRoot = temporaryRoot('nitpicker-errorprone-');
  const reportRoot = path.join(projectRoot, 'build/nitpicker');
  mkdirSync(reportRoot, { recursive: true });
  if (diagnostics !== undefined) {
    writeFileSync(
      path.join(reportRoot, 'errorprone.json'),
      JSON.stringify(diagnostics(projectRoot)),
    );
  }
  return { projectRoot, reportRoot };
}

function diagnostic(file: string): object {
  return {
    file,
    line: 4,
    column: 9,
    kind: 'WARNING',
    message: "[DeadException] Exception created but not thrown\n  Did you mean 'throw new X();'?",
  };
}

describe('readErrorProneFindings', () => {
  it('keeps main and test diagnostics as project-relative paths, with the route on every test finding', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      diagnostic(path.join(root, 'src/main/java/demo/A.java')),
      diagnostic(path.join(root, 'src/test/java/demo/ATest.java')),
      diagnostic(path.join(root, 'build/nitpicker/errorprone/generated/main/demo/A_Impl.java')),
    ]);

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java', 'src/test/java'],
      manifest: { testSourceRoots: ['src/test/java'] },
    });

    expect(
      findings.map((finding) => [finding['rule'], finding['path'], finding['message']]),
    ).toEqual([
      [
        'DeadException',
        'src/main/java/demo/A.java',
        "Exception created but not thrown. Did you mean 'throw new X();'?",
      ],
      [
        'DeadException',
        'src/test/java/demo/ATest.java',
        "Exception created but not thrown. Did you mean 'throw new X();'? If this is intended, add " +
          '{"rule":"errorprone/DeadException","paths":["src/test/java/demo/ATest.java"],"reason":"..."} ' +
          'to "exceptions" in nitpicker.config.json.',
      ],
    ]);
  });

  it('keeps the diagnostics of a source folder that is the project folder itself', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      diagnostic(path.join(root, 'demo/A.java')),
    ]);
    const options = { reportRoot, roots: [projectRoot], lintedRoots: [''] };

    expect(readErrorProneFindings(options).map((finding) => finding['path'])).toEqual([
      'demo/A.java',
    ]);
  });

  it('ends findings of checks that can hit intended code with the exceptions route', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      {
        file: path.join(root, 'src/main/java/demo/A.java'),
        line: 3,
        message: '[JdkObsolete] Stack is a nonstandard class',
      },
      diagnostic(path.join(root, 'src/main/java/demo/A.java')),
    ]);

    const messages = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src'],
    }).map((finding) => finding['message']);

    expect(messages).toEqual([
      'Stack is a nonstandard class. If this is intended, add {"rule":"errorprone/JdkObsolete","paths":["src/main/java/demo/A.java"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
      "Exception created but not thrown. Did you mean 'throw new X();'?",
    ]);
  });

  it('gives the JDK form of a Guava suggestion where the source set has no Guava', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) =>
      ['src/main/java/demo/A.java', 'src/test/java/demo/ATest.java'].map((file) => ({
        file: path.join(root, file),
        line: 4,
        message:
          "[ThrowSpecificExceptions] Throw something specific\n  Did you mean 'throw new VerifyException('?",
      })),
    );

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java', 'src/test/java'],
      manifest: { testSourceRoots: ['src/test/java'], guava: false, testGuava: true },
    });

    expect(
      findings.map((finding) => textOf(finding['message']).split(' If this is intended')[0]),
    ).toStrictEqual([
      "Throw something specific. Did you mean 'throw new IllegalStateException('?",
      "Throw something specific. Did you mean 'throw new VerifyException('?",
    ]);
  });

  it('drops NullAway on the arguments Lombok generates at its annotations and keeps written code', () => {
    const source = [
      'package demo;',
      'import lombok.*;',
      '@Data',
      'class A {',
      '  @Deprecated private int legacy() { return 1; }',
      '}',
    ].join('\n');
    const { projectRoot, reportRoot } = reportRootWith((root: string) => {
      const file = path.join(root, 'src/main/java/demo/A.java');
      mkdirSync(path.dirname(file), { recursive: true });
      writeFileSync(file, source);
      return [
        {
          file,
          line: 3,
          position: source.indexOf('@Data'),
          message: "[NullAway] passing @Nullable parameter 'x' where @NonNull is required",
        },
        {
          file,
          line: 5,
          position: source.indexOf('@Deprecated'),
          message: '[MethodCanBeStatic] Can be static',
        },
      ];
    });

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java'],
    });

    expect(
      findings.map((finding) => [finding['rule'], fieldOf(finding['location'], 'line')]),
    ).toStrictEqual([['MethodCanBeStatic', 5]]);
  });

  it('reports a missing report as a tool error instead of no findings', () => {
    const { projectRoot, reportRoot } = reportRootWith();

    expect(
      readErrorProneFindings({ reportRoot, roots: [projectRoot], lintedRoots: ['src'] }),
    ).toEqual([
      {
        tool: 'errorprone',
        rule: 'missing-report',
        path: '.',
        identity: 'missing-report',
        message: `Error Prone wrote no report at ${path.join(reportRoot, 'errorprone.json')}.`,
        classification: 'tool-error',
      },
    ]);
  });

  it('reports a truncated report as a tool error instead of crashing', () => {
    const { projectRoot, reportRoot } = reportRootWith();
    writeFileSync(path.join(reportRoot, 'errorprone.json'), '[{"file":');

    expect(
      readErrorProneFindings({ reportRoot, roots: [projectRoot], lintedRoots: ['src'] }).map(
        (finding) => [finding['rule'], finding['classification']],
      ),
    ).toEqual([['unreadable-report', 'tool-error']]);
  });

  it('reports diagnostics on files outside every project root as a tool error', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      diagnostic(path.join(root, 'src/main/java/demo/A.java')),
      diagnostic('/elsewhere/src/main/java/demo/B.java'),
    ]);

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java'],
    });

    expect(
      findings.map(({ rule, path: file, classification }) => [rule, file, classification]),
    ).toEqual([
      ['DeadException', 'src/main/java/demo/A.java', 'enforceable'],
      ['unmapped-path', '.', 'tool-error'],
    ]);
    expect(fieldOf(findings[1], 'message')).toBe(
      `Error Prone reported 1 file(s) outside the project (${projectRoot}), so their findings ` +
        'cannot be placed: /elsewhere/src/main/java/demo/B.java',
    );
  });

  it('leaves out diagnostics on a source folder the manifest names as outside the project', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      diagnostic(path.join(root, 'src/main/java/demo/A.java')),
      diagnostic(path.join(root, '../shared/src/main/java/demo/B.java')),
      diagnostic('/elsewhere/src/main/java/demo/C.java'),
    ]);

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java'],
      manifest: { outsideSourceRoots: ['../shared/src/main/java'] },
    });

    expect(findings.map(({ rule, path: file }) => [rule, file])).toEqual([
      ['DeadException', 'src/main/java/demo/A.java'],
      ['unmapped-path', '.'],
    ]);
    expect(fieldOf(findings[1], 'message')).toBe(
      `Error Prone reported 1 file(s) outside the project (${projectRoot}), so their findings ` +
        'cannot be placed: /elsewhere/src/main/java/demo/C.java',
    );
  });

  it('maps the long form of a project root that the build canonicalized', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      diagnostic(path.join(root, 'src/main/java/demo/A.java')),
    ]);
    const linked = path.join(temporaryRoot('nitpicker-errorprone-link-'), 'linked');
    symlinkSync(projectRoot, linked, 'dir');

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [linked, projectRoot],
      lintedRoots: ['src/main/java'],
    });

    expect(findings.map(({ path: file, classification }) => [file, classification])).toEqual([
      ['src/main/java/demo/A.java', 'enforceable'],
    ]);
  });

  it('keeps the findings of the other checks and names a crashed check in one tool error', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      diagnostic(path.join(root, 'src/main/java/demo/A.java')),
      {
        crash: 'ForEachIterable',
        file: path.join(root, 'src/main/java/demo/QueryVisitor.java'),
        line: 59,
        cause: 'java.lang.AssertionError: isSameType UNKNOWN',
      },
    ]);

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java'],
    });

    expect(
      findings.map(({ rule, identity, classification }) => [rule, identity, classification]),
    ).toEqual([
      ['DeadException', expect.any(String), 'enforceable'],
      ['check-crashed', 'check-crashed:ForEachIterable', 'tool-error'],
    ]);
    expect(fieldOf(findings[1], 'message')).toBe(
      "Error Prone's ForEachIterable check crashed on src/main/java/demo/QueryVisitor.java:59 " +
        '(java.lang.AssertionError: isSameType UNKNOWN), so it did not check that file; its findings in the ' +
        'other files and the findings of the other checks are kept. The crash is an Error Prone bug, not a ' +
        'problem in this code.',
    );
  });

  it('reports a known Error Prone crash as a notice, so a clean project still passes', () => {
    const cause =
      'java.lang.ClassCastException: class com.sun.tools.javac.tree.JCTree$JCIdent cannot be cast to ' +
      'class com.sun.source.tree.MemberSelectTree';
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      {
        crash: 'UnnecessarilyFullyQualified',
        file: path.join(root, 'src/main/java/demo/Registration.java'),
        line: 17,
        cause,
      },
    ]);

    expect(
      readErrorProneFindings({ reportRoot, roots: [projectRoot], lintedRoots: ['src/main/java'] }),
    ).toEqual([
      {
        tool: 'errorprone',
        rule: 'check-crashed',
        path: '.',
        identity: 'check-crashed:UnnecessarilyFullyQualified',
        message:
          "Error Prone's UnnecessarilyFullyQualified check crashed on src/main/java/demo/Registration.java:17 " +
          `(${cause}), a known Error Prone bug, so it did not check that file and only its findings there ` +
          'are missing. The crash is not a problem in this code.',
        classification: 'descriptive',
      },
    ]);
  });

  it('keeps an unknown crash of the same check a tool error, one note naming every file it crashed on', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) =>
      ['A', 'B'].map((name) => ({
        crash: 'UnnecessarilyFullyQualified',
        file: path.join(root, `src/main/java/demo/${name}.java`),
        line: 3,
        cause: '',
      })),
    );

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java'],
    });

    expect(findings.map(({ identity, classification }) => [identity, classification])).toEqual([
      ['check-crashed:UnnecessarilyFullyQualified', 'tool-error'],
    ]);
    expect(fieldOf(findings[0], 'message')).toBe(
      "Error Prone's UnnecessarilyFullyQualified check crashed on src/main/java/demo/A.java:3, " +
        'src/main/java/demo/B.java:3, so it did not check those files; its findings in the other files and ' +
        'the findings of the other checks are kept. The crash is an Error Prone bug, not a problem in this code.',
    );
  });

  it('reports the private enum IdentifierName crashed on as its finding, and the crash as a notice', () => {
    const cause =
      'com.google.errorprone.SourcePositionException: invalid source position: [65, -1)';
    const source = [
      'public class Migration {',
      '',
      '    private enum PARENT_KIND {',
      '        FIRST,',
      '        SECOND,',
      '        THIRD;',
      '    }',
      '}',
      '',
    ].join('\n');
    const { projectRoot, reportRoot } = reportRootWith((root: string) => {
      const file = path.join(root, 'src/main/java/demo/Migration.java');
      mkdirSync(path.dirname(file), { recursive: true });
      writeFileSync(file, source);
      return [{ crash: 'IdentifierName', file, line: 4, cause }];
    });

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java'],
    });

    expect(
      findings.map((finding) => [
        finding['rule'],
        finding['path'],
        fieldOf(finding['location'], 'line'),
        finding['classification'],
      ]),
    ).toEqual([
      ['IdentifierName', 'src/main/java/demo/Migration.java', 3, 'enforceable'],
      ['check-crashed', '.', undefined, 'descriptive'],
    ]);
    expect(fieldOf(findings[1], 'message')).toBe(
      "Error Prone's IdentifierName check crashed on src/main/java/demo/Migration.java:4 " +
        `(${cause}), a known Error Prone bug, so it did not check that file and only its findings there are ` +
        "missing. nitpicker reports the enum's name itself. The crash is not a problem in this code.",
    );
  });

  it('leaves the known IdentifierName crash a notice alone when no enum is above the line', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      {
        crash: 'IdentifierName',
        file: path.join(root, 'src/main/java/demo/Gone.java'),
        line: 4,
        cause: 'com.google.errorprone.SourcePositionException: invalid source position: [65, -1)',
      },
    ]);

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java'],
    });

    expect(findings.map(({ rule, classification }) => [rule, classification])).toEqual([
      ['check-crashed', 'descriptive'],
    ]);
  });

  it('keeps any other IdentifierName crash a tool error and reports no finding for it', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      {
        crash: 'IdentifierName',
        file: path.join(root, 'src/main/java/demo/A.java'),
        line: 2,
        cause: 'java.lang.NullPointerException',
      },
    ]);

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java'],
    });

    expect(findings.map(({ rule, classification }) => [rule, classification])).toEqual([
      ['check-crashed', 'tool-error'],
    ]);
  });

  it('leaves a report that is not an array to the ingest, which rejects it', () => {
    const { projectRoot, reportRoot } = reportRootWith();
    writeFileSync(path.join(reportRoot, 'errorprone.json'), '{"diagnostics":[]}');

    expect(() =>
      readErrorProneFindings({ reportRoot, roots: [projectRoot], lintedRoots: ['src/main/java'] }),
    ).toThrow('Error Prone report must be a JSON array of diagnostics');
  });

  it('drops a stream that Flux.using closes and keeps one that nothing closes', () => {
    const source = [
      'import reactor.core.publisher.Flux;',
      'class A {',
      '  Object closed() { return Flux.using(() -> Files.list(d), Flux::fromStream, Stream::close); }',
      '  Object leaked() { return Flux.fromStream(Files.list(d)); }',
      '}',
    ].join('\n');
    const { projectRoot, reportRoot } = reportRootWith((root: string) => {
      const file = path.join(root, 'src/main/java/demo/A.java');
      mkdirSync(path.dirname(file), { recursive: true });
      writeFileSync(file, source);
      function leak(marker: string, line: number): object {
        return {
          file,
          line,
          position: source.indexOf(marker) + 5,
          message:
            '[StreamResourceLeak] Streams that encapsulate a closeable resource should be closed',
        };
      }
      return [leak('Files.list(d), Flux', 3), leak('Files.list(d))', 4)];
    });

    const findings = readErrorProneFindings({
      reportRoot,
      roots: [projectRoot],
      lintedRoots: ['src/main/java'],
    });

    expect(
      findings.map((finding) => [finding['rule'], fieldOf(finding['location'], 'line')]),
    ).toEqual([['StreamResourceLeak', 4]]);
  });

  it('leaves out AnnotationPosition when the build enforces Spring Java Format', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      {
        file: path.join(root, 'src/main/java/demo/A.java'),
        line: 4,
        message:
          "[AnnotationPosition] Annotations should be positioned before modifiers\n  Did you mean 'public @Nullable X f()'?",
      },
      diagnostic(path.join(root, 'src/main/java/demo/A.java')),
    ]);
    const read = (javaStyle: string): unknown[] =>
      readErrorProneFindings({
        reportRoot,
        roots: [projectRoot],
        lintedRoots: ['src/main/java'],
        javaStyle,
      }).map(({ rule }) => rule);

    expect(read('spring')).toEqual(['DeadException']);
    expect(read('google')).toEqual(['AnnotationPosition', 'DeadException']);
  });
});

describe('errorProneFindings', () => {
  it('takes what was read ahead for the report folder and reads the report when nothing was', () => {
    const { projectRoot, reportRoot } = reportRootWith((root: string) => [
      diagnostic(path.join(root, 'demo/A.java')),
    ]);
    const context = { reportRoot, roots: [projectRoot], lintedRoots: [''] };

    expect(errorProneFindings({ [reportRoot]: [] }, context)).toEqual([]);
    expect(errorProneFindings({}, context)).toEqual(readErrorProneFindings(context));
    expect(errorProneFindings(undefined, context)).toHaveLength(1);
  });
});
