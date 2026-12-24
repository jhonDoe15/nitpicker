import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { javaExtractInProcess as recipe } from '../../../fix/recipes/extract/test-support/in-process/java-recipe.mts';
import { shapeOf } from '../extract/creation/factories.mts';
import { innerProblem } from '../extract/creation/factory-problems.mts';
import { nameClash } from '../extract/creation/result/interface-names.mts';
import { classNameFor, packageFolders, packageScanner } from '../extract/cross/shared-class.mts';
import { filesOf } from '../../../fix/recipes/extract/test-support/cross-sources.mts';
import { present } from '../tree/nodes.mts';
import { nodesOf, parseJava } from '../test-support/in-process/java-nodes.mts';
import type { NamedTypeHole } from '../extract-types.mts';

const DEMO = 'src/main/java/demo';
const HEADER = 'package demo;';
const SUPPORT = 'ReadSupport';
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-shared-'));
mkdirSync(path.join(root, DEMO), { recursive: true });
writeFileSync(path.join(root, 'Root.java'), 'class Root {}');
writeFileSync(path.join(root, DEMO, 'Kept.java'), 'class Kept {}');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('the name of a shared class', () => {
  it.each([
    ['the common start and end', 'SqlDateAdapter', 'SqlTimeAdapter', 'SqlAdapters'],
    ['a common start', 'ReadFile', 'ReadNet', SUPPORT],
    ['a shorter name that is all start', 'Read', 'ReadNet', SUPPORT],
    ['a plural end', 'DateTools', 'TimeTools', 'ToolsSupport'],
    ['one name that only extends the other', 'Read', 'Read', SUPPORT],
  ])('comes from %s', (_name, first, second, expected) => {
    expect(classNameFor([first, second])).toBe(expected);
  });

  it.each([
    ['names that share no word', 'Alpha', 'Beta'],
    ['names without words', '_', '$'],
  ])('is not made up for %s', (_name, first, second) => {
    expect(classNameFor([first, second])).toBe(undefined);
  });
});

describe('the folders of a package', () => {
  const main = ['java', 'kotlin', 'groovy'].map((lang) => `src/main/${lang}/demo`);

  it.each([
    ['a source set', DEMO, HEADER, main],
    ['no package', 'src/main/java', '', ['src/main/java/', 'src/main/kotlin/', 'src/main/groovy/']],
    ['a folder outside the package', 'src/main/java/other', HEADER, ['src/main/java/other']],
    ['the root folder', '', HEADER, ['']],
  ])('of %s', (_name, folder, packageLine, expected) => {
    expect(packageFolders(folder, packageLine)).toEqual(expected);
  });

  it('adds the other source sets the project has', () => {
    const scan = packageScanner(root);
    const tests = ['java', 'kotlin', 'groovy'].map((lang) => `src/main/${lang}/demo`);

    expect(scan.everySet(DEMO, HEADER)).toEqual(tests);
    expect(scan.everySet('lib/demo', HEADER)).toEqual(['lib/demo']);
  });

  it('adds no package path when a file names no package', () => {
    const folders = packageScanner(root).everySet('src/main/java', '');

    expect(folders).toEqual(['src/main/java/', 'src/main/kotlin/', 'src/main/groovy/']);
  });

  it('does not list a folder that leads outside the project', () => {
    const project = mkdtempSync(path.join(tmpdir(), 'nitpicker-inside-'));
    try {
      symlinkSync(root, path.join(project, 'linked'));

      expect(packageScanner(project)(['linked'])).toEqual([]);
    } finally {
      rmSync(project, { recursive: true, force: true });
    }
  });

  it('lists the files of the project root', () => {
    expect(packageScanner(root)(['']).map(({ name }) => name)).toEqual(['Root']);
  });
});

describe('the interface names of the constructors', () => {
  const util = { types: ['java.util.Date'] };

  it('clash when two argument lists read the same', () => {
    expect(nameClash([util, { types: ['java.sql.Date'] }], new Set())).toBe(true);
    expect(nameClash([util, util], new Set())).toBe(false);
  });
});

function copiesOf(body: string, members = '') {
  const tree = parseJava(
    `class C { ${members} Object a(String s) { ${body} } Object b(String s) { ${body} } }`,
  );
  return nodesOf(tree, 'method_declaration').filter((found) =>
    ['a', 'b'].includes(present(found.childForFieldName('name')).text),
  );
}

function holeOf(
  methods: ReturnType<typeof copiesOf>,
  { name, kind, type }: { name: string; kind: string; type: string },
): NamedTypeHole {
  const [a, b] = methods.map((method) => present(nodesOf(method, 'type_identifier', type)[0]));
  return {
    key: name,
    kind: 'type',
    name,
    usage: kind === 'creation' ? 'type' : 'exception',
    kinds: [kind],
    occurrences: [{ a: present(a), b: present(b) }],
  };
}

function shaped(
  methods: ReturnType<typeof copiesOf>,
  typeHoles: NamedTypeHole[],
  taken: string[] = [],
) {
  return shapeOf({
    methods,
    typeHoles,
    taken: new Set(taken),
    text: methods[0]?.tree.rootNode.text ?? '',
    base: '',
    unit: '  ',
    visibility: '',
  });
}

const CREATED = { name: 'T', kind: 'creation', type: 'StringBuilder' };

describe('the factories of the constructors that differ', () => {
  it('needs a free type parameter for what a factory throws', () => {
    const methods = copiesOf('return new StringBuilder(s);');
    const taken = ['E', ...Array.from({ length: 30 }, (_, index) => `E${String(index + 2)}`)];

    expect(shaped(methods, [holeOf(methods, CREATED)], taken).declined).toBe(
      'the shared code has no free names for its extra parameters',
    );
  });

  it('needs the same argument types in both copies', () => {
    const tree = parseJava(
      'class C { void a(String s) { new Made(s); } void b(int s) { new Made(s); } }',
    );
    const methods = nodesOf(tree, 'method_declaration');

    expect(shaped(methods, [holeOf(methods, { ...CREATED, type: 'Made' })]).declined).toBe(
      'the copies pass arguments of different types to a constructor',
    );
  });

  it('throws into the innermost catch around the constructor', () => {
    const body = [
      'try { try { return new StringBuilder(s); }',
      'catch (IllegalAccessException e) { return null; } }',
      'catch (ReflectiveOperationException e) { return null; }',
    ].join(' ');
    const methods = copiesOf(body);
    const inner = { name: 'I', kind: 'catch', type: 'IllegalAccessException' };
    const outer = { name: 'O', kind: 'catch', type: 'ReflectiveOperationException' };
    const holes = [CREATED, inner, outer].map((spec) => holeOf(methods, spec));
    const found = shaped(methods, holes);

    expect(found.tail?.map(({ declaration }) => declaration)).toEqual([
      'Class<I> failure',
      'Class<O> failureValue',
      'StringCreator<T, I> creator',
    ]);
  });

  it('cannot call a constructor of a member class without its outer instance', () => {
    const methods = copiesOf('return new Member();', 'class Member {}');
    const [a, b] = methods.map((method) =>
      present(nodesOf(method, 'type_identifier', 'Member')[0]),
    );
    const occurrence = { a: present(a), b: present(b) };

    expect(innerProblem(methods, [{ occurrence }])).toBe(
      'a constructor of a differing type is a member class that needs its outer instance',
    );
  });
});

function planned(files: Parameters<typeof recipe.plan>[0]['files']) {
  const { fixes, notes = [] } = recipe.plan({ files, projectRoot: '/nonexistent' });
  return [fixes.length, notes.map((note) => note.split('near-duplicate: ').at(-1))];
}

describe('the near-duplicates of two files', () => {
  it('declines a shared class name that a copy already uses', () => {
    const extra = '    private static final Object SqlAdapters = null;\n';

    expect(planned(filesOf({ extra }, { extra }))).toEqual([
      0,
      ['the name SqlAdapters is used in a copy'],
    ]);
  });
});

const BODY = [
  'List<String> picked = new ArrayList<>();',
  'for (String item : source) { if (item.length() < 3) { picked.add(item); } }',
  'String label = String.join(",", picked);',
  'return (label.length() > 0 ? "top" : "none:") + label;',
].join(' ');

function copy(name: string, parameter: string): string {
  return `String ${name}(${parameter} source) { ${BODY} }`;
}

function shadowed(name: string): string {
  return `${copy(name, 'List<String>')} void ${name}() {}`;
}

describe('the near-duplicates of methods that cannot be told apart', () => {
  const PLAIN = 'a copy is not a plain method';
  const head = `${HEADER}\nimport java.util.ArrayList;\nimport java.util.List;\n`;

  it('declines a copy that shares its line and name with an overload', () => {
    const text = `${head}class Align {\n${shadowed('pick')}\n${copy('take', 'Set<String>')}\n}\n`;

    expect(planned([{ path: `${DEMO}/Align.java`, text }])).toEqual([0, [PLAIN]]);
  });

  it('declines such a copy across two files', () => {
    const files = ['One', 'Two'].map((name) => ({
      path: `${DEMO}/${name}.java`,
      text: `${head}class ${name} {\n${shadowed('pick')}\n}\n`,
    }));

    expect(planned(files)).toEqual([0, [PLAIN]]);
  });
});
