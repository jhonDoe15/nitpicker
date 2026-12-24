import { describe, expect, it } from 'vitest';
import { inMemory, type MemoryFiles } from '../test-support/memory-project.mts';
import { answered, type Asked } from '../test-support/planned-request.mts';
import type { Planned } from '../typed/project-types.mts';
import { planMessage } from './forwarding-wrapper.mts';
import { targetOrigin, wrapperDeclaration } from './wrapper-target.mts';

const NAME = 'src/wrapper.ts';
const TARGET = { 'src/target.ts': 'export function target(a: number) {\n  return a;\n}\n' };
const IMPORT = "import { target } from './target.js';\n";
const NO_TARGET = {
  declined: 'the target is not a named import or a named export --fix can point callers at',
};

function originOf(source: string) {
  return inMemory({ ...TARGET, [NAME]: source }, (project) => {
    const found = wrapperDeclaration(project.sourceFile(NAME), 'run');
    return found === undefined ? 'none' : targetOrigin(project, { name: NAME, fn: found.fn });
  });
}

describe('targetOrigin', () => {
  it.each([
    'export const run = function (a: number) {\n  return target(a);\n};\n',
    'export const run = async (a: number) => await target(a);\n',
  ])('follows %j to the import', (source) => {
    expect(originOf(`${IMPORT}${source}`)).toEqual({
      module: 'src/target.ts',
      imported: 'target',
      local: 'target',
    });
  });

  it('follows a call to an export of the same module', () => {
    const source = 'export function a() {}\nexport function run() {\n  return a();\n}\n';

    expect(originOf(source)).toEqual({ module: NAME, imported: 'a', local: 'a' });
  });

  it.each([
    'export const run = 1;\n',
    'export const run = () => 1;\n',
    'export function run() {\n  go();\n}\n',
    'export function run() {}\n',
    'export function run() {\n  return unknown();\n}\n',
    'function a() {}\nexport function run() {\n  return a();\n}\n',
    "import { a } from 'package';\nexport const run = () => a();\n",
    'import { a } from missing;\nexport const run = () => a();\n',
  ])('finds no target in %j', (source) => {
    expect(originOf(source)).toBeUndefined();
  });
});

const WRAPPER = `${IMPORT}export function run(a: number) {\n  return target(a);\n}\n`;

function plan(files: MemoryFiles, overrides: Partial<Asked> = {}) {
  return answered(
    planMessage,
    { ...TARGET, [NAME]: WRAPPER, ...files },
    {
      name: NAME,
      messageId: 'forwardingWrapper',
      message: '`run` only forwards its parameters to `target`; import it as run }`',
      ...overrides,
    },
  );
}

function textsOf(planned: Planned | undefined, path: string) {
  return planned?.edits?.flatMap((edit) =>
    'text' in edit && edit.path === path ? [edit.text] : [],
  );
}

describe('the forwarding wrapper plan', () => {
  it.each(['something else', '`other` only forwards its parameters to `target`'])(
    'declines %j',
    (message) => {
      expect(plan({}, { message })).toEqual(NO_TARGET);
    },
  );

  it('keeps the other imports of an importer and adds the target', () => {
    const use = "import { run, other } from './wrapper.js';\nexport const x = run(other);\n";
    const files = { [NAME]: `${WRAPPER}export const other = 1;\n`, 'src/use.ts': use };

    expect(textsOf(plan(files), 'src/use.ts')).toEqual([
      "import { other } from './wrapper.js';\nimport { target } from './target.js';",
      'target',
    ]);
  });

  it('writes only the new import where the wrapper was the sole name', () => {
    const use = "import { run } from './wrapper.js';\nexport const x = run(1);\n";

    expect(textsOf(plan({ 'src/use.ts': use }), 'src/use.ts')).toEqual([
      "import { target } from './target.js';",
      'target',
    ]);
  });

  it('imports nothing new where the target is in the wrapper module', () => {
    const wrapper = 'export function a() {}\nexport function run() {\n  return a();\n}\n';
    const use = "import { run } from './wrapper.js';\nrun();\n";

    expect(textsOf(plan({ [NAME]: wrapper, 'src/use.ts': use }), 'src/use.ts')).toEqual([
      "import { a } from './wrapper.js';",
      'a',
    ]);
  });

  it('leaves an importer of something else alone', () => {
    const files = { 'src/use.ts': "import './wrapper.js';\n" };

    expect(textsOf(plan(files), 'src/use.ts')).toEqual([]);
  });

  it.each([
    "import * as all from './wrapper.js';\nall.run(1);\n",
    "export * from './wrapper.js';\n",
  ])('declines an importer such as %j', (use) => {
    expect(plan({ 'src/use.ts': use })).toEqual({
      declined: 'src/use.ts refers to the wrapper in a form --fix does not retarget',
    });
  });

  it('declines when an importer cannot be changed', () => {
    const use = "import { run } from './wrapper.js';\nrun(1);\n";
    const accepts = (name: string) => name !== 'src/use.ts';

    expect(plan({ 'src/use.ts': use }, { accepts })).toEqual({
      declined: 'a reference sits in a file --fix does not cover',
    });
  });

  it('declines when its own uses cannot be changed', () => {
    expect(plan({}, { messageId: 'other', accepts: () => false })).toEqual({
      declined: 'a reference sits in a file --fix does not cover',
    });
  });

  it('declines a change that would add errors', () => {
    const wrapper = `${IMPORT}export function run(a: number, b?: number) {\n  return target(a);\n}\n`;
    const use = "import { run } from './wrapper.js';\nrun(1, 2);\n";

    expect(plan({ [NAME]: wrapper, 'src/use.ts': use })).toEqual({
      declined: 'the change would add errors to src/use.ts',
    });
  });

  it('needs no import where the importer is the target module', () => {
    const target =
      "import { run } from './wrapper.js';\nexport function target(a: number) {\n  return a;\n}\nrun(1);\n";

    expect(textsOf(plan({ 'src/target.ts': target }), 'src/target.ts')).toEqual(['', 'target']);
  });
});
