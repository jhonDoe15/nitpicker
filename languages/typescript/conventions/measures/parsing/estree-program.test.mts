import { describe, expect, it } from 'vitest';
import { detectConventions } from '../../../../../shared/conventions/detect.mts';
import type { Convention } from '../../../../../shared/conventions/convention-types.mts';
import { parsedSource } from '../typescript-syntax.mts';
import { parseProgram } from './estree-program.mts';

const FILES: Readonly<Record<string, string>> = {
  'src/a.ts': 'export const a = 1;\n',
  'src/b.ts': 'export const b = 2;\n',
  'src/c.ts': 'export const c = 3;\n',
};

const source = {
  paths: () => Object.keys(FILES),
  readMany: (paths: readonly string[]) =>
    new Map(paths.map((file): [string, string | undefined] => [file, FILES[file]])),
};

function countingDefinition(id: string, calls: string[], parsed: Set<unknown>): Convention {
  return {
    id,
    label: id,
    options: ['parsed', 'unparsable'],
    fallback: 'parsed',
    files: ['**/*.ts'],
    measure: (text: string | undefined, file: string) => {
      calls.push(`${id}:${file}`);
      const program = parseProgram(text ?? '', file);
      parsed.add(program);
      return program.ast === undefined ? 'unparsable' : 'parsed';
    },
  };
}

describe('convention measures that parse a file', () => {
  it('measures every convention of one file before the next file, so each file is parsed once', () => {
    const calls: string[] = [];
    const parsed = new Set<unknown>();
    const definitions = [
      countingDefinition('demo.first', calls, parsed),
      countingDefinition('demo.second', calls, parsed),
    ];

    const detected = detectConventions({ definitions, source });

    expect(calls).toEqual([
      'demo.first:src/a.ts',
      'demo.second:src/a.ts',
      'demo.first:src/b.ts',
      'demo.second:src/b.ts',
      'demo.first:src/c.ts',
      'demo.second:src/c.ts',
    ]);
    expect(parsed.size).toBe(3);
    expect(detected['demo.second']?.counts).toEqual({ parsed: 3, unparsable: 0 });
  });

  it('parses a file again once its text changed', () => {
    const first = parseProgram('const a = 1;\n', 'x.ts');

    expect(parseProgram('const a = 1;\n', 'x.ts')).toBe(first);
    expect(parseProgram('const a = 2;\n', 'x.ts')).not.toBe(first);
    expect(parseProgram('const a = 2;\n', 'y.ts').ast?.type).toBe('Program');
  });

  it('builds the TypeScript tree of a file once for consecutive measures', () => {
    const first = parsedSource('const a = 1;\n', 'x.ts');

    expect(parsedSource('const a = 1;\n', 'x.ts').source).toBe(first.source);
    expect(parsedSource('const a = 1;\n', 'y.ts').source).not.toBe(first.source);
  });
});
