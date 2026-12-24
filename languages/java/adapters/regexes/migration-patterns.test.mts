import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { runsOnceInMigration } from './migration-patterns.mts';
import { withRegexDefects } from './regex-defects.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-migration-'));
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const SLOW = String.raw`"^[a-z]*[a-z0-9]*$"`;
const HANGING = String.raw`"^(a+)+$"`;
const BASE = 'org.flywaydb.core.api.migration.BaseJavaMigration';
const FLYWAY = `import ${BASE};\nclass V2__Links extends BaseJavaMigration`;

function reported(header: string, body: string): number {
  const text = `package quokka;\n${header} {\n${body}\n}\n`;
  writeFileSync(path.join(root, 'V2__Links.java'), text);
  const before = text.slice(0, text.indexOf('"')).split('\n');
  const finding = {
    tool: 'pmd',
    rule: 'BacktrackingRegex',
    path: 'V2__Links.java',
    identity: 'id',
    message: 'generic',
    location: { line: before.length, column: (before.at(-1) ?? '').length + 1 },
  };
  return withRegexDefects([finding], root).length;
}

const field = (pattern: string, modifiers = 'private static final') =>
  `  ${modifiers} Pattern LINK = Pattern.compile(${pattern});`;

describe('a pattern in a database migration', () => {
  it.each([
    [FLYWAY, 'public void migrate(Context c)'],
    [`class V2__Links extends ${BASE}`, 'public void migrate(final Context c)'],
    [
      'import liquibase.change.custom.*;\nclass Links implements CustomTaskChange',
      'public void execute(Database d)',
    ],
    [
      'import io.mongock.api.annotations.*;\n@ChangeUnit(id = ID)\nclass Links',
      '@Execution public void change()',
    ],
  ])('may take quadratic time, since it runs once: %s', (header, entry) => {
    const use = `${entry} { LINK.matcher(value).find(); }`;
    expect(reported(header, `  ${entry} { value.matches(${SLOW}); }`)).toBe(0);
    expect(reported(header, `${field(SLOW)}\n${use}`)).toBe(0);
    expect(
      reported(
        header,
        `${field(SLOW)}\n${entry} { run(); }\nprivate void run() { LINK.split(v); }`,
      ),
    ).toBe(0);
  });

  it.each([HANGING, '"^([a-z]*[a-z0-9]*;)*$"', '"^a*a*a*a*a*$"', String.raw`"^(a*)\\1*b$"`])(
    'is still reported when it can hang: %s',
    (pattern) => {
      expect(reported(FLYWAY, field(pattern))).toBe(1);
    },
  );

  it.each([
    field(SLOW, 'static final'),
    `  static boolean is(String s) { return s.matches(${SLOW}); }`,
    `  public boolean migrate(String s) { return s.matches(${SLOW}); }`,
    `${field(SLOW)}\n  public static boolean is(String s) { return LINK.matcher(s).matches(); }`,
    [
      field(SLOW),
      '  public boolean is(String s) { return run(s); }',
      '  private boolean run(String s) { return LINK.matcher(s).matches(); }',
    ].join('\n'),
    `${field(SLOW)}\n}\nclass Other {\n  boolean is(V2__Links l) { return l.LINK.matcher(s).find(); }`,
  ])('is still reported when other code can reach it: %s', (body) => {
    expect(reported(FLYWAY, body)).toBe(1);
  });

  it('is still reported outside every class', () => {
    expect(runsOnceInMigration(`import ${BASE};\nclass Links {}`, 0)).toBe(false);
  });

  it('is still reported in any other class', () => {
    expect(reported('class V2__Links', field(SLOW))).toBe(1);
    expect(reported('class V2__Links extends BaseJavaMigration', field(SLOW))).toBe(1);
    expect(reported('import org.flywaydb.core.Flyway;\nclass Links', field(SLOW))).toBe(1);
  });
});
