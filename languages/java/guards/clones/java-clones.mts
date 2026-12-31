import { existsSync, readFileSync } from 'node:fs';
import { projectFile } from '../../../../shared/ingest/report-records.mts';
import { memoized } from '../../../../shared/values/caching/memoized.mts';
import { fieldOf, numberOr, textOf } from '../../../../shared/values/readers.mts';
import { javaOutline } from './members.mts';
import { isCloneNoise, judgedWindow, type JudgedWindow } from './noise.mts';

type WindowsOfFile = (line: number) => (endLine: number) => JudgedWindow;

export function javaCloneNoise(projectRoot: string): (clone: object) => boolean {
  const windowsOf = memoized((file: string): WindowsOfFile | undefined => {
    const absolute = projectFile(projectRoot, file);
    if (!file.endsWith('.java') || absolute === undefined || !existsSync(absolute)) {
      return undefined;
    }
    const outline = javaOutline(readFileSync(absolute, 'utf8'));
    return memoized((line: number) =>
      memoized((endLine: number) => judgedWindow({ outline, window: { line, endLine } })),
    );
  });
  function sideOf(side: unknown, lines: unknown): JudgedWindow | undefined {
    const line = numberOr(fieldOf(side, 'line'), Number.NaN);
    const endLine = numberOr(fieldOf(side, 'endLine'), line + numberOr(lines, 1) - 1);
    return windowsOf(textOf(fieldOf(side, 'file')))?.(line)(endLine);
  }
  return (clone) => {
    const left = sideOf(fieldOf(clone, 'first'), fieldOf(clone, 'lines'));
    const right = sideOf(fieldOf(clone, 'second'), fieldOf(clone, 'lines'));
    return left !== undefined && right !== undefined && isCloneNoise(left, right);
  };
}
