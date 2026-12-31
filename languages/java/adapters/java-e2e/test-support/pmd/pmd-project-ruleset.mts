import { cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { collectJavaFindings } from '../../../java-diff.mts';

export type Build = 'gradle' | 'maven';
export type Setup = {
  readonly build: Build;
  readonly variant: Variant;
  readonly command: string;
  readonly temporary: string[];
};
export type Variant = 'answered' | 'handback' | 'relative' | 'rejected' | 'unparsed';
export type Run = { readonly rows: readonly string[]; readonly reports: string };

const fixture = path.resolve(import.meta.dirname, '../../fixtures/pmd-project-ruleset');
const variants = path.join(fixture, 'variants');
const MAVEN: Build = 'maven';
const POM = `<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>pmd</groupId>
  <artifactId>pmd</artifactId>
  <version>1.0</version>
  <properties>
    <maven.compiler.release>21</maven.compiler.release>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
</project>
`;
const PROJECT_RULES = new Set([
  'AvoidUsingVolatile',
  'ControlStatementBraces',
  'NoFor',
  'NoForEach',
  'NoPrintln',
  'Qualified',
  'ShortVariable',
  'SupXBad',
  'UnnecessaryWarningSuppression',
  'rule-crashed',
]);

const VARIANT_XML: Readonly<Record<Variant, string>> = {
  answered: path.join(variants, 'answered.xml'),
  handback: path.join(variants, 'handback.xml'),
  relative: path.join(variants, 'relative.xml'),
  rejected: path.join(variants, 'rejected.xml'),
  unparsed: path.join(variants, 'unparsed/ruleset.xml'),
};
const UNPARSED: Variant = 'unparsed';

function projectOf({ build, variant, temporary }: Setup): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-pmd-project-'));
  temporary.push(root);
  if (build === MAVEN) {
    writeFileSync(path.join(root, 'pom.xml'), POM);
  } else {
    writeFileSync(path.join(root, 'settings.gradle'), "rootProject.name = 'pmd'\n");
    writeFileSync(
      path.join(root, 'build.gradle'),
      "plugins { id 'java' }\nrepositories { mavenCentral() }\n",
    );
    writeFileSync(
      path.join(root, 'gradle.properties'),
      'nitpicker.pmd.projectConfig=config/pmd/ruleset.xml\n',
    );
  }
  mkdirSync(path.join(root, 'src'), { recursive: true });
  cpSync(path.join(fixture, 'src'), path.join(root, 'src'), { recursive: true });
  cpSync(path.join(fixture, 'config'), path.join(root, 'config'), { recursive: true });
  cpSync(VARIANT_XML[variant], path.join(root, 'config/pmd/ruleset.xml'));
  if (variant === UNPARSED) {
    cpSync(
      path.join(variants, 'unparsed/Broken.java'),
      path.join(root, 'src/main/java/demo/Broken.java'),
    );
  }
  return root;
}

export function runPmd(setup: Setup, environment: Record<string, string | undefined>): Run {
  const { build, command, temporary, variant } = setup;
  const reports = mkdtempSync(path.join(tmpdir(), 'nitpicker-pmd-project-reports-'));
  temporary.push(reports);
  const project = projectOf(setup);
  const findings = collectJavaFindings(project, {
    ...(build === MAVEN ? { maven: command } : { gradle: command }),
    policy: {
      toolPrecedence: { pmd: ['project'] },
      ...(variant === UNPARSED ? { javaStyle: 'none' } : {}),
    },
    reportDirectory: reports,
    environment,
  });
  const rows = findings
    .filter(({ tool }) => tool === 'pmd')
    .map(
      ({ rule, path: file, location, message }) =>
        `${rule} ${path.basename(file)} ${JSON.stringify(location)} ${message.replace(/ If this is intended.*$/s, '')}`,
    )
    .sort();
  return { rows, reports: build === MAVEN ? project : reports };
}

export function engineOnlyRows(rows: readonly string[]): string[] {
  return rows.filter((row) => row.startsWith('ThreadLocalNeverRemoved Sessions.java'));
}

export function projectRows(rows: readonly string[]): string[] {
  return rows.filter((row) => PROJECT_RULES.has(row.replace(/ .*$/, '')));
}

export function reportFiles(directory: string, name: string): string[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name === name)
    .map((entry) => path.join(entry.parentPath, entry.name));
}

export function engineSarifs(directory: string): string[] {
  return reportFiles(directory, 'pmd-engine.sarif');
}

export function engineNotices(directory: string): string[] {
  return ['engine-notice-pmd.json', 'engine-notice-pmd-engine-only.json'].flatMap((name) =>
    reportFiles(directory, name),
  );
}

export function engineFallbacks(directory: string): string[] {
  return reportFiles(directory, 'pmd-engine-fallback.txt').map((file) =>
    readFileSync(file, 'utf8'),
  );
}

function row(
  rule: string,
  line: number,
  column: number,
  message: string,
  file = 'App.java',
): string {
  return `${rule} ${file} ${JSON.stringify({ line, column })} ${message}`;
}

const VOLATILE = row(
  'AvoidUsingVolatile',
  7,
  26,
  'Use of modifier volatile is not recommended. Hold the value in the matching java.util.concurrent.atomic class (AtomicInteger, AtomicReference) instead of a volatile field.',
);
const BRACES = row('ControlStatementBraces', 21, 20, 'braces please.');
const CRASHED = `rule-crashed App.java undefined PMD's SupXBad crashed on 2 files and did not check them: App.java, Sessions.java. The other rules checked these files. The crash is a bug in the rule, not a problem in this code.`;
function println(line: number, column: number, file?: string): string {
  return row('NoPrintln', line, column, 'no println.', file);
}
const PRINTLNS = [println(20, 31), println(22, 9), println(27, 9)];
const ANSWERED = [VOLATILE, BRACES, ...PRINTLNS, CRASHED].sort();

export const PROJECT_ROWS: Readonly<Record<Variant, readonly string[]>> = {
  answered: ANSWERED,
  handback: ANSWERED,
  relative: [...ANSWERED, row('NoForEach', 20, 9, 'no forEach.')].sort(),
  rejected: [],
  unparsed: [
    ...ANSWERED,
    row('NoFor', 6, 9, 'no for.', 'Broken.java'),
    println(7, 13, 'Broken.java'),
  ].sort(),
};
