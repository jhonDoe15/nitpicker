import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { FORMAT_ERRORS, formatFindings, unreadFormatLines } from './format-findings.mts';

const FILE = '/work/app/src/main/java/p/C.java';
const ERROR = `${FILE}:4:3: error: expected token: '\\'; generated x instead`;

describe('files the Java formatter cannot read', () => {
  const made: string[] = [];

  afterEach(() => {
    for (const directory of made.splice(0)) {
      rmSync(directory, { recursive: true, force: true });
    }
  });

  it('accepts errors on the files it was given, with their source excerpts', () => {
    const stderr = ['Picked up JAVA_TOOL_OPTIONS: -Da=b', ERROR, '  void g() {', '  ^', ''].join(
      '\n',
    );

    expect(unreadFormatLines(stderr, [FILE, '/work/app/src/main/java/p/Good.java'])).toEqual([
      ERROR,
    ]);
  });

  it('accepts an error on the last line with no excerpt', () => {
    expect(unreadFormatLines(ERROR, [FILE])).toEqual([ERROR]);
  });

  it('accepts an excerpt whose source line is blank', () => {
    expect(unreadFormatLines([ERROR, '^'].join('\n'), [FILE])).toEqual([ERROR]);
  });

  it('refuses any other output, so a formatter crash still fails the run', () => {
    expect(
      unreadFormatLines(`${ERROR}\nException in thread "main" java.lang.Error`, [FILE]),
    ).toBeUndefined();
    expect(unreadFormatLines(ERROR, ['/work/app/Other.java'])).toBeUndefined();
    expect(unreadFormatLines('', [FILE])).toBeUndefined();
  });

  it('reports each unread file as a descriptive processing error', () => {
    const reportRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-format-'));
    made.push(reportRoot);
    writeFileSync(path.join(reportRoot, 'format.txt'), '');
    writeFileSync(
      path.join(reportRoot, FORMAT_ERRORS),
      `${ERROR}\n/elsewhere/D.java:1:2: error: bad`,
    );

    expect(formatFindings({ reportRoot, roots: ['/work/app'], javaStyle: 'google' })).toEqual([
      {
        tool: 'google-java-format',
        rule: 'processing-error',
        path: 'src/main/java/p/C.java',
        identity: 'processing-error:src/main/java/p/C.java',
        message:
          "google-java-format could not read this file, so its format was not checked: expected token: '\\'; generated x instead",
        classification: 'descriptive',
        location: { line: 4, column: 3 },
      },
      {
        tool: 'google-java-format',
        rule: 'processing-error',
        path: '/elsewhere/D.java',
        identity: 'processing-error:/elsewhere/D.java',
        message: 'google-java-format could not read this file, so its format was not checked: bad',
        classification: 'descriptive',
        location: { line: 1, column: 2 },
      },
    ]);
  });
});
