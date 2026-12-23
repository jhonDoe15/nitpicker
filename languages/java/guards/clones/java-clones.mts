import { existsSync, readFileSync } from 'node:fs';
import { projectFile } from '../../../../shared/ingest/report-records.mts';
import { fieldOf, numberOr, textOf } from '../../../../shared/values/readers.mts';
import { javaOutline, type JavaOutline } from './members.mts';
import { isCloneNoise } from './noise.mts';
import type { OutlinedWindow } from './windows.mts';

const projectFileOf: (root: string, file: string) => string | undefined = projectFile;

export function javaCloneNoise(projectRoot: string): (clone: object) => boolean {
  const outlines = new Map<string, JavaOutline | undefined>();
  function outlineOf(file: string): JavaOutline | undefined {
    if (!outlines.has(file)) {
      const absolute = projectFileOf(projectRoot, file);
      const readable = file.endsWith('.java') && absolute !== undefined && existsSync(absolute);
      outlines.set(file, readable ? javaOutline(readFileSync(absolute, 'utf8')) : undefined);
    }
    return outlines.get(file);
  }
  function sideOf(side: unknown, lines: unknown): OutlinedWindow | undefined {
    const outline = outlineOf(textOf(fieldOf(side, 'file')));
    const line = numberOr(fieldOf(side, 'line'), Number.NaN);
    const endLine = numberOr(fieldOf(side, 'endLine'), line + numberOr(lines, 1) - 1);
    return outline === undefined ? undefined : { outline, window: { line, endLine } };
  }
  return (clone) => {
    const left = sideOf(fieldOf(clone, 'first'), fieldOf(clone, 'lines'));
    const right = sideOf(fieldOf(clone, 'second'), fieldOf(clone, 'lines'));
    return left !== undefined && right !== undefined && isCloneNoise(left, right);
  };
}
