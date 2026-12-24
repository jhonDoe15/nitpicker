import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { stripTypeScriptTypes } from 'node:module';
import { describe, expect, it } from 'vitest';
import { coverageOfFile, writeV8Coverage } from './v8-coverage.mts';
import { fieldAt } from '../../../../../scripts/json/fields.mts';
import { fieldOf, fieldsOf, parseJson } from '../../../../../shared/values/readers.mts';
import type { FunctionCoverage } from './executed-script.mts';
import { temporaryRoots } from '../../test-support/temporary-roots.mts';

type ScriptCoverage = { readonly url: string; readonly functions: readonly FunctionCoverage[] };
type Project = {
  readonly root: string;
  readonly covered: string;
  readonly untouched: string;
  readonly view: string;
  readonly kinds: string;
};

const SOURCE = [
  'export function pick(flag: boolean): number {',
  '  if (flag) {',
  '    return 1;',
  '  }',
  '  return 2;',
  '}',
  '',
].join('\n');

const roots = temporaryRoots();

function scriptCoverage(file: string, count: number): ScriptCoverage {
  const start = SOURCE.indexOf('function');
  const end = SOURCE.lastIndexOf('}') + 1;
  const elseStart = SOURCE.indexOf('  return 2');
  return {
    url: pathToFileURL(file).href,
    functions: [
      {
        functionName: '',
        isBlockCoverage: true,
        ranges: [{ startOffset: 0, endOffset: SOURCE.length, count: 1 }],
      },
      {
        functionName: 'pick',
        isBlockCoverage: true,
        ranges: [
          { startOffset: start, endOffset: end, count },
          { startOffset: elseStart, endOffset: end - 1, count: 0 },
        ],
      },
    ],
  };
}

const KINDS = [
  'export enum Kind {',
  '  A,',
  '}',
  'export function kindName(kind: Kind): string {',
  "  return kind === Kind.A ? 'a' : 'b';",
  '}',
  '',
].join('\n');

function mockedScript(file: string): ScriptCoverage {
  return {
    url: `${pathToFileURL(file).href}?node-test-mock=0`,
    functions: [
      {
        functionName: '',
        isBlockCoverage: true,
        ranges: [{ startOffset: 0, endOffset: 1, count: 1 }],
      },
    ],
  };
}

function projectWith(
  processes: readonly number[],
  extraScripts: (covered: string) => readonly ScriptCoverage[] = () => [],
): Project {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-v8-'));
  roots.push(root);
  mkdirSync(path.join(root, 'src'));
  mkdirSync(path.join(root, 'v8'));
  const covered = path.join(root, 'src/pick.ts');
  const untouched = path.join(root, 'src/untouched.js');
  writeFileSync(covered, SOURCE);
  writeFileSync(untouched, 'export const sign = (value) => (value > 0 ? 1 : -1);\n');
  writeFileSync(path.join(root, 'src/view.tsx'), 'export const View = () => <p />;\n');
  writeFileSync(path.join(root, 'src/kinds.ts'), KINDS);
  for (const [index, count] of processes.entries()) {
    writeFileSync(
      path.join(root, 'v8', `coverage-${String(index)}.json`),
      JSON.stringify({
        result: [
          scriptCoverage(covered, count),
          { url: 'node:fs', functions: [] },
          ...extraScripts(covered),
        ],
      }),
    );
  }
  return {
    root,
    covered,
    untouched,
    view: path.join(root, 'src/view.tsx'),
    kinds: path.join(root, 'src/kinds.ts'),
  };
}

async function coverageOf(project: Project): Promise<unknown> {
  const outputFile = path.join(project.root, 'reports/coverage-final.json');
  await writeV8Coverage({
    coverageDirectory: path.join(project.root, 'v8'),
    sourceFiles: [project.covered, project.untouched, project.view, project.kinds],
    outputFile,
    sourcesDirectory: undefined,
  });
  return parseJson(readFileSync(outputFile, 'utf8'));
}

describe('V8 coverage as istanbul coverage', () => {
  it('maps the branches of a TypeScript file node ran with its types stripped', async () => {
    const project = projectWith([1]);

    const coverage = await coverageOf(project);

    expect(fieldAt(coverage, project.covered, 'b')).toEqual({ 0: [1, 0] });
    expect(fieldAt(coverage, project.covered, 'branchMap', '0')).toEqual({
      loc: { start: { line: 2, column: 2 }, end: { line: 4, column: null } },
      type: 'if',
      locations: [
        { start: { line: 2, column: 2 }, end: { line: 4, column: null } },
        { start: {}, end: {} },
      ],
      line: 2,
    });
  });

  it('adds up the counts of a file that several test processes loaded', async () => {
    const project = projectWith([1, 2]);

    const coverage = await coverageOf(project);

    expect(fieldAt(coverage, project.covered, 'b')).toEqual({ 0: [3, 0] });
    expect(fieldAt(coverage, project.covered, 'f')).toEqual({ 0: 3 });
  });

  it('reports a source file no test loaded as uncovered and skips files node cannot run', async () => {
    const project = projectWith([1]);

    const coverage = await coverageOf(project);

    expect(fieldAt(coverage, project.untouched, 'b')).toEqual({ 0: [0, 0] });
    expect(Object.keys(fieldsOf(coverage))).not.toContain(project.view);
  });

  it('maps a source file no test loaded back through the transform when it has an enum', async () => {
    const project = projectWith([1]);

    const coverage = await coverageOf(project);

    expect(
      Object.values(fieldsOf(fieldAt(coverage, project.kinds, 'fnMap'))).map((entry) => [
        fieldOf(entry, 'name'),
        fieldOf(entry, 'line'),
      ]),
    ).toEqual([
      ['(anonymous_0)', 1],
      ['kindName', 4],
    ]);
    expect(
      Object.values(fieldsOf(fieldAt(coverage, project.kinds, 'branchMap'))).map((entry) => [
        fieldOf(entry, 'type'),
        fieldOf(entry, 'line'),
      ]),
    ).toEqual([['cond-expr', 5]]);
    expect(fieldAt(coverage, project.kinds, 'b')).toEqual({ 0: [0, 0] });
  });

  it('skips the script node:test generates for a mocked module', async () => {
    const project = projectWith([1], (covered) => [mockedScript(covered)]);

    const coverage = await coverageOf(project);

    expect(fieldAt(coverage, project.covered, 'b')).toEqual({ 0: [1, 0] });
    expect(fieldAt(coverage, project.covered, 'f')).toEqual({ 0: 1 });
  });
});

describe('the coverage converted for one file', () => {
  it.each([
    ['the entry of the file', { '/p/a.ts': { s: 1 }, '/p/b.ts': { s: 2 } }, 1],
    ['the only entry, whatever it is named', { '/p/other.ts': { s: 3 } }, 3],
  ])('is %s', (_name, data, statements) => {
    expect(coverageOfFile('/p/a.ts', data)).toStrictEqual({ s: statements, path: '/p/a.ts' });
  });

  it('is none when several entries name other files', () => {
    expect(coverageOfFile('/p/a.ts', { '/p/b.ts': {}, '/p/c.ts': {} })).toBeUndefined();
  });
});

describe('V8 coverage of scripts it cannot take as written', () => {
  it('reads a CommonJS source as a script and ignores functions that are no list', async () => {
    const project = projectWith([1]);
    const script = path.join(project.root, 'src/tool.cjs');
    writeFileSync(script, 'with (Math) { module.exports = PI; }\n');
    writeFileSync(
      path.join(project.root, 'v8', 'other.json'),
      JSON.stringify({ result: [{ url: pathToFileURL(script).href }] }),
    );
    const outputFile = path.join(project.root, 'out.json');

    await writeV8Coverage({
      coverageDirectory: path.join(project.root, 'v8'),
      sourceFiles: [script],
      outputFile,
      sourcesDirectory: undefined,
    });

    expect(fieldAt(parseJson(readFileSync(outputFile, 'utf8')), script, 'path')).toBe(script);
  });

  it('counts nothing for a file of types whose source map maps no code', async () => {
    const project = projectWith([]);
    const types = path.join(project.root, 'src/types.ts');
    const source = 'export type Name = string;\n';
    writeFileSync(types, source);
    const url = pathToFileURL(types).href;
    writeFileSync(
      path.join(project.root, 'v8', 'mapped.json'),
      JSON.stringify({
        result: [{ url, functions: mockedScript(types).functions }],
        'source-map-cache': { [url]: { data: { mappings: '', sources: [] } } },
      }),
    );
    const sources = path.join(project.root, 'sources');
    mkdirSync(sources);
    writeFileSync(path.join(sources, 'ran.json'), JSON.stringify({ url, source: ';' }));
    const outputFile = path.join(project.root, 'out.json');

    await writeV8Coverage({
      coverageDirectory: path.join(project.root, 'v8'),
      sourceFiles: [types],
      outputFile,
      sourcesDirectory: sources,
    });

    expect(fieldAt(parseJson(readFileSync(outputFile, 'utf8')), types, 'b')).toStrictEqual({});
  });
});
