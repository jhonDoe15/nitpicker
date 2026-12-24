import { describe, expect, it } from 'vitest';
import { readerFor } from '../extract/creation/exceptions/constructors.mts';
import {
  headerOf,
  importsFor,
  meaningProblem,
  packageOf,
  unusedImports,
} from '../extract/cross/names/imports.mts';
import { inheritedProblem } from '../extract/cross/names/inherited.mts';
import { importEditing } from '../extract/cross/names/qualified.mts';
import { javaParsing, nodeOf } from '../test-support/in-process/java-nodes.mts';

const { parseJava, parseTree } = await javaParsing();

const SPACED = 'import java . util.List;';
const INHERITED =
  'a copy uses a type that a supertype of its class declares as a member, which the shared class does not inherit';
const UNKNOWN =
  'a supertype of a copy is not in the project, so it may declare a member type the shared class does not inherit';

function sourceOf(file: string, text: string) {
  return { file, text, rootNode: parseJava(text) };
}

describe('the imports of a file', () => {
  it('leaves out an import it cannot read', () => {
    const root = parseJava(`${SPACED}\nimport a.Other;\nclass C {}`);

    expect(importsFor(root, new Set(['List', 'Other']))).toEqual(['import a.Other;']);
  });

  it('has no header and no package when the file starts with code', () => {
    const root = parseJava('class C {}');

    expect([headerOf(root), packageOf(root)]).toEqual(['', '']);
  });

  it('takes the leading comments as the header', () => {
    const root = parseJava('// one\n/* two */\npackage demo;\n// three\nclass C {}');

    expect(headerOf(root)).toBe('// one\n/* two */');
  });

  it('never calls a static or a wildcard import unused', () => {
    const root = parseJava(
      `import static a.B.c;\nimport d.*;\n${SPACED}\nimport e.F;\nclass C { F f; }`,
    );
    const used = nodeOf(root, 'field_declaration');
    const edit = { start: used.startIndex, end: used.endIndex, text: '' };

    expect(unusedImports(root, [edit]).map(({ found }) => found.name)).toEqual(['e.F']);
  });

  it.each([
    ['nothing to compare', ['class Own { }'], ['{ }']],
    ['a type both files declare', ['class Own { }'], ['Own']],
    ['a type of the package', ['class Other { }'], ['Sibling']],
  ])('finds one meaning for %s', (_name, classes, texts) => {
    const sources = classes.map((text) => sourceOf('A.java', text));
    const twice = [...sources, ...sources];

    expect(meaningProblem({ sources: twice, texts, siblings: new Set(['Sibling']) })).toBe(
      undefined,
    );
  });
});

function inherits(owner: string, files: Readonly<Record<string, string>> = {}, words = 'Member') {
  const root = parseJava(owner);
  const sources = Object.entries(files).map(([file, content]) => sourceOf(file, content));
  return inheritedProblem({
    methods: [nodeOf(root, 'method_declaration', 'void run() {}')],
    texts: [words],
    typeSources: readerFor('/nonexistent', sources, parseTree),
  });
}

const RUN = 'void run() {}';
const BASE = 'class Base { class Member {} }';

describe('the member types a copy inherits', () => {
  it.each([
    ['an anonymous class', `class C { Object o = new Base() { ${RUN} }; } ${BASE}`, {}],
    ['a class of the same file', `class C extends Base { ${RUN} } ${BASE}`, {}],
    ['an interface that extends another', `interface C extends Base { ${RUN} } ${BASE}`, {}],
    [
      'a class named in full',
      `class C extends lib.Base { ${RUN} }`,
      { 'lib/Base.java': `package lib;\n${BASE}` },
    ],
    [
      'an imported class',
      `import lib.Base;\nclass C extends Base { ${RUN} }`,
      { 'lib/Base.java': `package lib;\n${BASE}` },
    ],
    ['a class of the default package', `class C extends Base { ${RUN} }`, { 'Base.java': BASE }],
    [
      'a supertype reached twice',
      `class C extends Base implements Other { ${RUN} }`,
      {
        'Base.java': 'class Base extends Root {}',
        'Other.java': 'interface Other extends Root {}',
        'Root.java': 'class Root { class Member {} }',
      },
    ],
  ])('are read through %s', (_name, owner, files) => {
    expect(inherits(owner, files)).toBe(INHERITED);
  });

  it('are not known when a supertype is missing', () => {
    expect(inherits(`class C extends Gone { ${RUN} }`)).toBe(UNKNOWN);
  });

  it('do not matter to code that names no type', () => {
    expect(inherits(`class C extends Gone { ${RUN} }`, {}, 'value')).toBe(undefined);
  });

  it('do not include those of Object', () => {
    expect(inherits(`class C extends java.lang.Object { ${RUN} }`)).toBe(undefined);
  });
});

function rewritten(imports: string, body: string, added: string) {
  const text = `${imports}class C { ${body} }`;
  const root = parseJava(text);
  const method = nodeOf(root, 'method_declaration');
  const edit = { start: method.startIndex, end: method.endIndex, text: added };
  const result = importEditing(root, text, [edit]);
  return result.edits?.map((found) => found.text);
}

describe('the import edits for moved code', () => {
  const uses = 'void a() { List x; } java.awt.List other;';

  it.each([
    [
      'before a later name',
      'import java.util.List;\nimport java.util.Map;\n',
      'import java.awt.List;\nimport java.util.Map;',
    ],
    [
      'after the imports when no name is later',
      'import java.util.List;\nimport a.B;\n',
      'import a.B;\nimport java.awt.List;',
    ],
  ])('puts the new import %s', (_name, imports, block) => {
    const edits = rewritten(imports, uses, 'shared();');

    expect(edits?.at(-1)).toBe(block);
  });
});
