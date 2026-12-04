import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { collectJavaFindings } from '../../../java-diff.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const engineAvailable = findEngine(process.env) !== undefined;
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const maven = process.env['NITPICKER_MAVEN'] ?? 'mvn';
const POM = `<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>skip</groupId>
  <artifactId>skip</artifactId>
  <version>1.0</version>
  <properties>
    <maven.compiler.release>21</maven.compiler.release>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
</project>
`;
type Build = 'gradle' | 'maven';
const EMPTY_SPOTBUGS_REPORT =
  '{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"SpotBugs","rules":[]}},"results":[]}]}';
const EXPECTED_ROW = [
  'CT_CONSTRUCTOR_THROW Guarded.java Be wary of letting constructors throw exceptions. Make the class final',
  ' (records already are), or validate in a static factory method before calling a private constructor.',
  ' If this is intended, add {"rule":"spotbugs/CT_CONSTRUCTOR_THROW","paths":["src/main/java/demo/Guarded.java"],',
  '"reason":"..."} to "exceptions" in nitpicker.config.json.',
].join('');
const temporary: string[] = [];

const GUARDED = `package demo;

public class Guarded {
  private final int size;

  public Guarded(int size) {
    if (size < 0) {
      throw new IllegalArgumentException("negative size");
    }
    this.size = size;
  }

  public int size() {
    return size;
  }
}
`;

function projectWithGuarded(build: Build): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-skip-'));
  temporary.push(root);
  if (build === 'maven') {
    writeFileSync(path.join(root, 'pom.xml'), POM);
  } else {
    writeFileSync(path.join(root, 'settings.gradle'), "rootProject.name = 'skip'\n");
    writeFileSync(
      path.join(root, 'build.gradle'),
      "plugins { id 'java' }\nrepositories { mavenCentral() }\n",
    );
  }
  mkdirSync(path.join(root, 'src/main/java/demo'), { recursive: true });
  writeFileSync(path.join(root, 'src/main/java/demo/Guarded.java'), GUARDED);
  return root;
}

function filesNamed(directory: string, name: string): string[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name === name)
    .map((entry) => path.join(entry.parentPath, entry.name));
}

function run(
  build: Build,
  environment: Record<string, string>,
): { rows: string[]; reports: string } {
  const reports = mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-skip-reports-'));
  temporary.push(reports);
  const project = projectWithGuarded(build);
  const findings = collectJavaFindings(project, {
    ...(build === 'maven' ? { maven } : { gradle }),
    policy: {},
    reportDirectory: reports,
    environment: { ...process.env, ...environment },
  });
  const rows = findings
    .filter(({ tool }) => tool === 'spotbugs')
    .map(({ rule, path: file, message }) => `${rule} ${path.basename(file)} ${message}`);
  return { rows, reports: build === 'maven' ? project : reports };
}

describe.skipIf(!enabled).each(['gradle', 'maven'] as const)(
  'a %s module whose enabled SpotBugs detectors the engine covers',
  (build) => {
    afterAll(() => {
      for (const directory of temporary) {
        rmSync(directory, { recursive: true, force: true });
      }
    });

    it('reports what SpotBugs reports without starting it', (context) => {
      context.skip(
        !engineAvailable,
        'the engine binary is what answers for the covered detectors, so there is nothing to compare without it',
      );
      const started = run(build, { NITPICKER_ENGINE: 'off' });
      const skipped = run(build, { NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow' });

      expect(started.rows).toEqual([EXPECTED_ROW]);
      expect(skipped.rows).toEqual([EXPECTED_ROW]);
      expect(filesNamed(started.reports, 'spotbugs-aux-classpath.txt')).toHaveLength(1);
      const [stub] = filesNamed(skipped.reports, 'spotbugs.sarif');
      expect(readFileSync(stub ?? '', 'utf8')).toBe(EMPTY_SPOTBUGS_REPORT);
      expect(filesNamed(skipped.reports, 'spotbugs-aux-classpath.txt')).toEqual([]);
    }, 180_000);

    it('reports what SpotBugs reports when the engine runs beside it, and when it fails there', (context) => {
      context.skip(
        !engineAvailable,
        'the engine binary is what runs beside SpotBugs, so there is nothing to compare without it',
      );
      const beside = run(build, {});
      const wrapper = path.join(
        mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-engine-wrapper-')),
        'engine',
      );
      temporary.push(path.dirname(wrapper));
      writeFileSync(
        wrapper,
        [
          '#!/bin/sh',
          'case " $* " in *" _SpotBugs "*) echo broken >&2; exit 3;; esac',
          `exec "${findEngine(process.env) ?? ''}" "$@"`,
          '',
        ].join('\n'),
      );
      chmodSync(wrapper, 0o755);
      const failed = run(build, { NITPICKER_ENGINE: wrapper });

      expect(beside.rows).toEqual([EXPECTED_ROW]);
      expect(failed.rows).toEqual([EXPECTED_ROW]);
      const [sarif] = filesNamed(beside.reports, 'spotbugs.sarif');
      expect(readFileSync(sarif ?? '', 'utf8')).not.toBe(EMPTY_SPOTBUGS_REPORT);
    }, 180_000);
  },
);
