import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { collectJavaFindings } from '../../../java-diff.mts';
import { reportFiles } from '../../test-support/pmd/pmd-project-ruleset.mts';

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
  @DEPENDENCIES@
</project>
`;
const MAVEN_LIBRARIES = `<dependencies>
    <dependency>
      <groupId>org.springframework</groupId><artifactId>spring-jdbc</artifactId><version>6.2.10</version>
    </dependency>
    <dependency>
      <groupId>jakarta.persistence</groupId><artifactId>jakarta.persistence-api</artifactId><version>3.1.0</version>
    </dependency>
    <dependency>
      <groupId>jakarta.servlet</groupId><artifactId>jakarta.servlet-api</artifactId><version>6.0.0</version>
    </dependency>
  </dependencies>`;
const GRADLE_LIBRARIES = `dependencies {
  implementation 'org.springframework:spring-jdbc:6.2.10'
  implementation 'jakarta.persistence:jakarta.persistence-api:3.1.0'
  implementation 'jakarta.servlet:jakarta.servlet-api:6.0.0'
}
`;
type Build = 'gradle' | 'maven';
const EMPTY_SPOTBUGS_REPORT =
  '{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"SpotBugs","rules":[]}},"results":[]}]}';
const EXPECTED_ROW = [
  'CT_CONSTRUCTOR_THROW Guarded.java:8 Be wary of letting constructors throw exceptions. Make the class final',
  ' (records are), or validate in a static factory before a private constructor.',
  ' Abstract class: move what throws into the subclass factory.',
  ' If this is intended, add {"rule":"spotbugs/CT_CONSTRUCTOR_THROW","paths":["src/main/java/demo/Guarded.java"],',
  '"reason":"..."} to "exceptions" in nitpicker.config.json.',
].join('');
const temporary: string[] = [];

// A row as the run reports it: rule, file and line, then the rule's hint with the exception to add.
// Rows come back sorted: SpotBugs and the engine order findings differently.
function sqlRow(rule: string, file: string, line: number): string {
  return [
    `${rule} ${file}:${String(line)} Pass values as bind parameters`,
    ' (:name with JdbcClient or NamedParameterJdbcTemplate, setParameter in JPA;',
    ' a list binds as in (:ids)) and never build query text from input.',
    ` If this is intended, add {"rule":"spotbugs/${rule}","paths":["src/main/java/demo/${file}"],`,
    '"reason":"..."} to "exceptions" in nitpicker.config.json.',
  ].join('');
}

const SQL_ROWS = [
  sqlRow('SQL_INJECTION_JPA', 'Lookup.java', 16),
  sqlRow('SQL_INJECTION_SPRING_JDBC', 'Reports.java', 22),
  sqlRow('SQL_INJECTION_SPRING_JDBC', 'Reports.java', 26),
];

const LOOKUP = `package demo;

import jakarta.persistence.EntityManager;
import jakarta.servlet.http.Cookie;
import jakarta.servlet.http.HttpServletResponse;
import java.util.List;

public final class Lookup {
  private final EntityManager entities;

  public Lookup(EntityManager entities) {
    this.entities = entities;
  }

  public List<?> byName(String name) {
    return entities.createQuery("select u from User u where u.name = '" + name + "'").getResultList();
  }

  public void remember(HttpServletResponse response, String id) {
    response.addCookie(new Cookie("id", id));
  }
}
`;

const REPORTS = `package demo;

import java.util.List;
import java.util.Map;
import org.springframework.jdbc.core.namedparam.NamedParameterJdbcTemplate;
import org.springframework.jdbc.core.simple.JdbcClient;

public final class Reports {
  private final NamedParameterJdbcTemplate named;
  private final JdbcClient client;

  public Reports(NamedParameterJdbcTemplate named, JdbcClient client) {
    this.named = named;
    this.client = client;
  }

  private String build(String status) {
    return "select email from account where status = '" + status + "'";
  }

  public List<String> byNamed(String status) {
    return named.queryForList(build(status), Map.of(), String.class);
  }

  public List<String> byClient(String status) {
    return client.sql(build(status)).query(String.class).list();
  }

  public List<String> bound(String status) {
    return named.queryForList("select email from account where status = :s", Map.of("s", status), String.class);
  }
}
`;
type Module = {
  readonly sources: Readonly<Record<string, string>>;
  readonly libraries: boolean;
};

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

const GUARDED_MODULE: Module = {
  sources: { 'src/main/java/demo/Guarded.java': GUARDED },
  libraries: false,
};
const SQL_MODULE: Module = {
  sources: { 'src/main/java/demo/Lookup.java': LOOKUP, 'src/main/java/demo/Reports.java': REPORTS },
  libraries: true,
};

function projectOf(build: Build, { sources, libraries }: Module): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-skip-'));
  temporary.push(root);
  if (build === 'maven') {
    writeFileSync(
      path.join(root, 'pom.xml'),
      POM.replace('@DEPENDENCIES@', libraries ? MAVEN_LIBRARIES : ''),
    );
  } else {
    writeFileSync(path.join(root, 'settings.gradle'), "rootProject.name = 'skip'\n");
    writeFileSync(
      path.join(root, 'build.gradle'),
      `plugins { id 'java' }\nrepositories { mavenCentral() }\n${libraries ? GRADLE_LIBRARIES : ''}`,
    );
  }
  for (const [name, text] of Object.entries(sources)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
  return root;
}

function run(
  build: Build,
  environment: Record<string, string>,
  module: Module = GUARDED_MODULE,
): { rows: string[]; reports: string } {
  const reports = mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-skip-reports-'));
  temporary.push(reports);
  const project = projectOf(build, module);
  const findings = collectJavaFindings(project, {
    ...(build === 'maven' ? { maven } : { gradle }),
    policy: {},
    reportDirectory: reports,
    environment: { ...process.env, ...environment },
  });
  const rows = findings
    .filter(({ tool }) => tool === 'spotbugs')
    .map(
      ({ rule, path: file, location, message }) =>
        `${rule} ${path.basename(file)}:${String(location?.line)} ${message}`,
    )
    .sort();
  return { rows, reports: build === 'maven' ? project : reports };
}

const NOTICE = 'engine-notice-spotbugs.json';

const ENGINE_FAILED_ROW =
  'engine-unavailable .:undefined The SpotBugs patterns that run on the engine did not run: the engine failed: ';

describe.skipIf(!enabled).each(['gradle', 'maven'] as const)(
  'a %s module whose enabled SpotBugs detectors the engine covers',
  (build) => {
    afterAll(() => {
      for (const directory of temporary) {
        rmSync(directory, { recursive: true, force: true });
      }
    });

    it('reports the covered row from the engine without starting SpotBugs', (context) => {
      context.skip(!engineAvailable, 'the engine binary is what answers for the covered detectors');
      const skipped = run(build, { NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow' });

      expect(skipped.rows).toEqual([EXPECTED_ROW]);
      const [stub] = reportFiles(skipped.reports, 'spotbugs.sarif');
      expect(readFileSync(stub ?? '', 'utf8')).toBe(EMPTY_SPOTBUGS_REPORT);
      expect(reportFiles(skipped.reports, 'spotbugs-aux-classpath.txt')).toEqual([]);
      expect(reportFiles(skipped.reports, NOTICE)).toEqual([]);
    }, 180_000);

    it('leaves the covered detectors out of SpotBugs and gives a notice when the engine is off', () => {
      const off = run(build, { NITPICKER_ENGINE: 'off' });

      expect(off.rows).toEqual([]);
      expect(reportFiles(off.reports, NOTICE)).toHaveLength(1);
    }, 180_000);

    it('reports the row when the engine runs beside SpotBugs, and a tool error when it fails there', (context) => {
      context.skip(!engineAvailable, 'the engine binary is what runs beside SpotBugs');
      const beside = run(build, { NITPICKER_SPOTBUGS_JVM: '1' });
      const wrapper = path.join(
        mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-engine-wrapper-')),
        'engine',
      );
      temporary.push(path.dirname(wrapper));
      writeFileSync(
        wrapper,
        [
          '#!/bin/sh',
          'broken() { echo broken >&2; exit 3; }',
          'for last; do :; done',
          'case " $* " in *" _SpotBugs "*) broken;; *" java-module "*) grep -q _SpotBugs "$last" && broken;; esac',
          `exec "${findEngine(process.env) ?? ''}" "$@"`,
          '',
        ].join('\n'),
      );
      chmodSync(wrapper, 0o755);
      const failed = run(build, { NITPICKER_ENGINE: wrapper });

      expect(beside.rows).toEqual([EXPECTED_ROW]);
      const [sarif] = reportFiles(beside.reports, 'spotbugs.sarif');
      expect(readFileSync(sarif ?? '', 'utf8')).not.toBe(EMPTY_SPOTBUGS_REPORT);
      expect(failed.rows).toHaveLength(1);
      expect(failed.rows[0]?.startsWith(ENGINE_FAILED_ROW)).toBe(true);
    }, 180_000);

    it('reports the SQL injection rows the engine takes over, and none when it is off', (context) => {
      context.skip(!engineAvailable, 'the engine binary is what answers for the SQL patterns');
      const engine = run(build, {}, SQL_MODULE);
      const without = run(build, { NITPICKER_ENGINE: 'off' }, SQL_MODULE);

      expect(engine.rows).toEqual(SQL_ROWS);
      expect(without.rows).toEqual([]);
    }, 180_000);
  },
);
