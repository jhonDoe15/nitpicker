import { describe, expect, it } from 'vitest';
import {
  type EngineFinding,
  OUTSIDE_PROJECT,
} from '../../../../../../shared/engine/engine-rows.mts';
import { withEngineNoticesSync } from '../../../../../../shared/engine/notices/notice-scope.mts';
import { noteRefusedFiles, noteUnansweredFiles } from './unanswered-files.mts';

function row(file: string, rule: string, message: string): EngineFinding {
  return { file, rule, line: 1, column: 1, message };
}

function failuresOf(run: () => void): string[] {
  return withEngineNoticesSync(run).failures.map(({ message }) => message);
}

function unread(files: string): string {
  return `Nitpicker's own lint rules did not run: the engine cannot read ${files}. Rewrite what the engine cannot read as standard JavaScript or TypeScript, or exclude the files.`;
}

const none: ReadonlyMap<string, string> = new Map();

describe('files the engine gave no answer for', () => {
  it('names the files it cannot read and the ones it has no types for', () => {
    const findings = [
      row('src/flow.js', '!parse', 'not valid TypeScript'),
      row('src/typed.ts', '!types', 'no answer'),
    ];
    const answered = {
      refused: none,
      outside: () => false,
      typedFiles: new Set(['src/typed.ts']),
    };

    expect(
      failuresOf(() => {
        noteUnansweredFiles(findings, answered);
      }),
    ).toEqual([
      unread('src/flow.js (not valid TypeScript)'),
      "Nitpicker's own lint rules that need types did not run: the engine has no types for src/typed.ts (no answer). nitpicker does not start ESLint or the oxlint JavaScript plugin host in their place; install or fix the engine to check them.",
    ]);
  });

  it('says nothing about refused files, files without typed rules and files outside the project', () => {
    const findings = [
      row('src/broken.ts', '!parse', 'refused'),
      row('src/plain.ts', '!types', 'no answer'),
      row('src/outside.ts', '!types', OUTSIDE_PROJECT),
    ];
    const answered = {
      refused: new Map([['src/broken.ts', 'refused']]),
      outside: () => true,
      typedFiles: new Set(['src/outside.ts']),
    };

    expect(
      failuresOf(() => {
        noteUnansweredFiles(findings, answered);
      }),
    ).toEqual([]);
  });

  it('lists at most twenty files', () => {
    const findings = Array.from({ length: 23 }, (_, index) =>
      row(`src/${String(index)}.js`, '!parse', 'refused'),
    );
    const answered = { refused: none, outside: () => false, typedFiles: new Set<string>() };
    const firstTwenty = findings.slice(0, 20).map(({ file }) => `${file} (refused)`);

    expect(
      failuresOf(() => {
        noteUnansweredFiles(findings, answered);
      }),
    ).toEqual([unread(`${firstTwenty.join(', ')} and 3 more`)]);
  });
});

describe('files the engine and the TypeScript parser refuse', () => {
  const refused = new Map([['src/old.js', 'HTML-like comment']]);
  const place = { line: 1, column: 1, severity: 2, message: 'Unexpected token' };

  it('fails the run when the linter read the file', () => {
    const results = [{ filePath: 'src/old.js', messages: [place] }];

    expect(
      failuresOf(() => {
        noteRefusedFiles(refused, results);
      }),
    ).toEqual([unread('src/old.js (HTML-like comment)')]);
  });

  it('leaves it at the parse error when the linter reports one', () => {
    const results = [{ filePath: 'src/old.js', messages: [{ ...place, fatal: true as const }] }];

    expect(
      failuresOf(() => {
        noteRefusedFiles(refused, results);
      }),
    ).toEqual([]);
  });
});
