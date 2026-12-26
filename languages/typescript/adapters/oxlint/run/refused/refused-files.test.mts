import { describe, expect, it } from 'vitest';
import { refusedByEveryParser, refusedLine } from './refused-files.mts';

const SOURCES = new Map([
  ['/project/map.sourcemap.js', '{"version":3,"file":"file.min.js","sources":[]}\n'],
  ['/project/decorated.ts', 'class A { @a?.() b = 1; }\n'],
  ['/project/fine.ts', 'export const value = 1;\n'],
]);

function read(filename: string): string {
  const source = SOURCES.get(filename);
  if (source === undefined) {
    throw new Error(`no source for ${filename}`);
  }
  return source;
}

function row(file: string, rule: string) {
  return { file, rule, line: 1, column: 1, message: 'refused' };
}

describe('files no parser accepts', () => {
  it('answers files ESLint could not parse either, and hands back the ones it parses or cannot read', async () => {
    const findings = [
      row('map.sourcemap.js', '!parse'),
      row('decorated.ts', '!parse'),
      row('fine.ts', '!types'),
      row('missing.ts', '!parse'),
    ];

    expect(await refusedByEveryParser('/project', findings, read)).toEqual(
      new Map([['map.sourcemap.js', 'refused']]),
    );
  });

  it('reads no file when the engine parsed every file', async () => {
    const findings = [row('fine.ts', '!types')];

    const refused = await refusedByEveryParser('/project', findings, () => {
      throw new Error('read a file');
    });

    expect(refused.size).toBe(0);
  });

  it('says why none of our own rules runs on the file', () => {
    expect(refusedLine('map.sourcemap.js')).toBe(
      "nitpicker: map.sourcemap.js does not parse, so none of nitpicker's own rules runs on it\n",
    );
  });
});
