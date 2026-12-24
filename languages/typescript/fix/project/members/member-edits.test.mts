import type TypeScript from 'typescript';
import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { memoryContext, memoryProject, sourceFileOf } from '../test-support/program-project.mts';
import type { Project } from '../typed/project-types.mts';
import type { UnusedTarget } from '../typed/reuse-views.mts';
import { descendants } from '../extract/syntax.mts';
import { declarationNames } from './test-only-export.mts';
import { destructuringEdit, locatedMember, planFinding } from './unused-members.mts';

const ts = typescriptApi();
const FILE = 'src/a.ts';

function target(overrides: Partial<UnusedTarget> = {}): UnusedTarget {
  return { name: 'draw', path: FILE, kind: 'function', members: new Map(), ...overrides };
}

function memberIn(project: Project, name: string, file = FILE): TypeScript.Node {
  const found = descendants(sourceFileOf(project, file)).find(
    (node) =>
      (ts.isPropertySignature(node) || ts.isBindingElement(node)) && node.name.getText() === name,
  );
  if (found === undefined) {
    throw new TypeError(`No member ${name}`);
  }
  return found;
}

function planned(source: string, member = 'size', accepts?: (name: string) => boolean) {
  const project = memoryProject({ [FILE]: source });
  const result = planFinding(memoryContext(project, accepts), project, {
    target: target(),
    member,
    memberDeclaration: memberIn(project, member),
  });
  return result.declined ?? result.edits;
}

describe('planFinding', () => {
  it('declines the only destructured property', () => {
    const source = 'export function draw({ size }: { size?: number }) {}\n';
    expect(planned(source)).toBe('draw.size it is the only property');
  });

  it('declines a binding that no parameter destructures', () => {
    const source = 'const { size } = { size: 1 };\nexport function draw() {}\n';
    expect(planned(source)).toBe('draw.size is not in a destructured parameter');
  });

  it('removes a member that shares its line, and one that ends the line without a break', () => {
    const inline = 'export interface O { colour?: string; size?: number }\n';
    const own = 'export interface O {\n  size?: number }\n';
    expect([planned(inline), planned(own)]).toEqual([
      [{ type: 'replace', path: FILE, start: 37, end: 51, text: '' }],
      [{ type: 'replace', path: FILE, start: 21, end: 36, text: '' }],
    ]);
  });

  it('declines a type in a file --fix does not cover', () => {
    const source = 'export interface O { size?: number }\n';
    expect(planned(source, 'size', () => false)).toBe(
      'the type sits in a file --fix does not cover',
    );
  });

  it('declines a type declared outside the project', () => {
    const project = memoryProject({ [FILE]: 'export function draw() {}\n' });
    const outside = memoryProject({ 'src/types.ts': 'export interface O { size?: number }\n' });
    const result = planFinding(
      memoryContext(project, (name) => name === FILE),
      project,
      {
        target: target(),
        member: 'size',
        memberDeclaration: memberIn(outside, 'size', 'src/types.ts'),
      },
    );
    expect(result).toEqual({ declined: 'the type sits in a file --fix does not cover' });
  });
});

describe('destructuringEdit', () => {
  it.each([
    ['another function and a value', 'const other = () => 1;\nconst draw = 1;\n'],
    ['a variable without a value', 'declare const draw: unknown;\n'],
    ['no declaration', 'export const x = 1;\n'],
  ])('edits nothing for %s', (_name, source) => {
    const project = memoryProject({ [FILE]: source });
    expect(destructuringEdit(project, { target: target(), member: 'size' })).toEqual({});
  });

  it('edits nothing for a file the project does not have', () => {
    const project = memoryProject({ [FILE]: '' });
    const gone = target({ path: 'src/gone.ts' });
    expect(destructuringEdit(project, { target: gone, member: 'size' })).toEqual({});
  });

  it('keeps the other properties of an arrow function', () => {
    const source =
      'export const draw = ({ colour, size }: { colour: string; size: number }) => 1;\n';
    const project = memoryProject({ [FILE]: source });
    expect(destructuringEdit(project, { target: target(), member: 'size' })).toEqual({
      edit: { type: 'replace', path: FILE, start: 21, end: 37, text: '{ colour }' },
    });
  });
});

describe('locatedMember', () => {
  const size = ts.factory.createIdentifier('size');
  const wanted = target({ members: new Map([['size', size]]) });
  const targets = [
    target({ name: 'other' }),
    target({ path: 'src/b.ts' }),
    target({ kind: 'component' }),
    wanted,
  ];

  it('finds the target of the same name, file and kind', () => {
    const finding = { path: FILE, symbol: 'draw.size' };
    expect(locatedMember({ targets }, finding, 'function')).toEqual([
      { target: wanted, member: 'size', memberDeclaration: size },
    ]);
  });

  it.each(['draw.missing', 'gone.size'])('finds nothing for %s', (symbol) => {
    expect(locatedMember({ targets }, { path: FILE, symbol }, 'function')).toEqual([]);
  });
});

describe('declarationNames', () => {
  it.each([
    ['const one = 1, [two] = [2], { three } = {};', ['one']],
    ['function one() {}', ['one']],
    ['class One {}', ['One']],
    ['type One = 1;', ['One']],
    ['interface One {}', ['One']],
    ['enum One {}', []],
    ['export default function () {}', []],
  ])('names what %s declares', (source, names) => {
    const file = ts.createSourceFile('a.ts', source, ts.ScriptTarget.Latest, true);
    const found = file.statements.flatMap((statement) => declarationNames(statement));
    expect(found.map(({ name }) => name)).toEqual(names);
  });
});
