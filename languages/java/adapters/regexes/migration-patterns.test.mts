import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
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
    FLYWAY,
    `class V2__Links extends ${BASE}`,
    'import liquibase.change.custom.*;\nclass Links implements CustomTaskChange',
    'import io.mongock.api.annotations.ChangeUnit;\n@ChangeUnit(id = "", order = "")\nclass Links',
  ])('may take polynomial time, since it runs once: %s', (header) => {
    const body = `  public void execute() { value.matches(${SLOW}); }`;
    expect(reported(header.replaceAll('"', "'"), body)).toBe(0);
    expect(reported(header.replaceAll('"', "'"), field(SLOW))).toBe(0);
  });

  it('is still reported when it can hang, or when other code can reach it', () => {
    expect(reported(FLYWAY, field(HANGING))).toBe(1);
    expect(reported(FLYWAY, field(String.raw`"^([a-z]*[a-z0-9]*;)*$"`))).toBe(1);
    expect(reported(FLYWAY, field(SLOW, 'static final'))).toBe(1);
    expect(reported(FLYWAY, `  static boolean is(String s) { return s.matches(${SLOW}); }`)).toBe(
      1,
    );
  });

  it('is still reported in any other class', () => {
    expect(reported('class V2__Links', field(SLOW))).toBe(1);
    expect(reported('class V2__Links extends BaseJavaMigration', field(SLOW))).toBe(1);
    expect(reported('import org.flywaydb.core.Flyway;\nclass Links', field(SLOW))).toBe(1);
  });
});
