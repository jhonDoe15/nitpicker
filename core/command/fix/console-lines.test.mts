import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  CONSOLE_LINE_LIMIT,
  FIX_LOG_FILE,
  cappedLines,
  sectionText,
  writeFixLog,
} from './console-lines.mts';
import { fieldOf, parseJson } from '../../../shared/values/readers.mts';
import { FIXES_FILE, reportDryRun } from './dry-run-report.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';

const { temporaryRoot } = useGitFixtures();

function outputRoot() {
  return temporaryRoot('nitpicker-console-lines-');
}

const numbered = (count: number) =>
  Array.from({ length: count }, (_, index) => `line ${String(index)}`);

describe('cappedLines', () => {
  it('keeps a list of up to the limit', () => {
    expect(cappedLines(numbered(CONSOLE_LINE_LIMIT), 'x.log')).toEqual(
      numbered(CONSOLE_LINE_LIMIT),
    );
  });
  it('cuts a longer list to the limit and says how many more there are', () => {
    expect(cappedLines(numbered(CONSOLE_LINE_LIMIT + 7), 'x.log')).toEqual([
      ...numbered(CONSOLE_LINE_LIMIT),
      '... and 7 more, see x.log',
    ]);
  });
});

describe('sectionText', () => {
  it('prints nothing for an empty section', () => {
    expect(sectionText({ heading: 'Fix notes', lines: [] }, 'x.log')).toBe('');
  });
});

describe('writeFixLog', () => {
  it('writes every line to fix.log only when a section was cut, and removes an older log', () => {
    const root = outputRoot();
    const lines = numbered(CONSOLE_LINE_LIMIT + 5);

    writeFixLog(root, [{ heading: 'Fix notes', lines }]);
    const written = readFileSync(path.join(root, FIX_LOG_FILE), 'utf8');
    writeFixLog(root, [{ heading: 'Fix notes', lines: numbered(2) }]);

    expect(written).toBe(`Fix notes:\n${lines.map((line) => `  ${line}\n`).join('')}`);
    expect(existsSync(path.join(root, FIX_LOG_FILE))).toBe(false);
  });
});

describe('reportDryRun', () => {
  it('lists the first fixes and points to fixes.json for the rest', () => {
    const root = outputRoot();
    const fixes = Array.from({ length: CONSOLE_LINE_LIMIT + 3 }, (_, index) => ({
      tool: 'format',
      safety: 'safe',
      files: [`f${String(index)}.txt`],
    }));
    const lines: string[] = [];

    reportDryRun({ write: (text: string) => lines.push(text) }, root, {
      patch: Buffer.alloc(0),
      fixes,
    });

    const shown = fixes
      .slice(0, CONSOLE_LINE_LIMIT)
      .map(({ files }) => `  format would rewrite ${files[0] ?? ''}\n`);
    expect(lines).toEqual([
      `Fixes that --fix would apply (dry run, nothing was written to your files): ${String(fixes.length)}\n${shown.join('')}  ... and 3 more, see ${path.join(root, FIXES_FILE)}\n`,
      `Patch: ${path.join(root, 'fix.patch')}\nFixes: ${path.join(root, FIXES_FILE)}\n`,
    ]);
    expect(fieldOf(parseJson(readFileSync(path.join(root, FIXES_FILE), 'utf8')), 'fixes')).toEqual(
      fixes,
    );
  });
});

describe('reportDryRun of fixes of findings', () => {
  it('names the recipe of each finding, and the tool of a rewrite without one', () => {
    const lines: string[] = [];
    const finding = { tool: 'demo', rule: 'shout', path: 'a.txt', line: 2 };

    reportDryRun({ write: (text: string) => lines.push(text) }, outputRoot(), {
      patch: Buffer.alloc(0),
      fixes: [
        { safety: 'safe', files: ['a.txt'], finding, alsoFindings: [{ ...finding, line: 3 }] },
        { safety: 'safe', files: ['b.txt', 'c.txt'] },
      ],
    });

    expect(lines[0]).toBe(
      'Fixes that --fix would apply (dry run, nothing was written to your files): 3\n' +
        '  a.txt:2 demo/shout (recipe, safe)\n' +
        '  a.txt:3 demo/shout (recipe, safe)\n' +
        '  fixer would rewrite b.txt, c.txt\n',
    );
  });
});
