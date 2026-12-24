import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { normalizeTypeScriptDiagnostics } from '../../static-checks/typescript.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { withoutLongTypes } from './long-types.mts';

const ts = typescriptApi();
const writtenProject = temporaryProjectMaker('nitpicker-long-types-');

const MEMBERS = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];
const parameters = (type: string) => MEMBERS.map((name) => `${name}: ${type}`).join(', ');
const union = (type: string) => MEMBERS.map((name) => `{ ${name}: ${type} }`).join(' | ');

const PROJECT = {
  '.git/HEAD': '',
  'one/c.ts': 'export class C { private a = 1; }\n',
  'two/c.ts': 'export class C { private a = 1; }\n',
  'app/main.ts': [
    "import type { C as A } from '../one/c';",
    "import type { C as B } from '../two/c';",
    'declare const tuple: [A, A, A, A, A, A];',
    'declare const source: A;',
    `declare function call(${parameters('A')}): A;`,
    `declare const either: ${union('A')};`,
    'export const elements: [B, B, B, B, B, B] = tuple;',
    `export const callback: (${parameters('B')}) => B = call;`,
    `export const members: ${union('B')} = either;`,
    'export const short: B = source;',
    '',
  ].join('\n'),
};

function findingsIn(folder: string) {
  const root = path.join(
    writtenProject(
      Object.fromEntries(
        Object.entries(PROJECT).map(([file, text]) => [path.posix.join(folder, file), text]),
      ),
    ),
    folder,
  );
  const program = ts.createProgram({
    rootNames: [path.join(root, 'app/main.ts')],
    options: { strict: true, noEmit: true, types: [] },
  });
  return normalizeTypeScriptDiagnostics({
    ts,
    diagnostics: ts.getPreEmitDiagnostics(program),
    projectRoot: path.join(root, 'app'),
    analyzerName: 'typescript-typecheck',
    configRelativePath: 'tsconfig.json',
  });
}

describe('the identity of a finding whose types the compiler cuts short', () => {
  it('is the same in checkouts whose paths differ in length', () => {
    const [near, far] = ['a', 'a-longer-folder-name/below'].map(findingsIn);

    expect(near).toHaveLength(4);
    expect(far?.map(({ identity }) => identity)).toEqual(near?.map(({ identity }) => identity));
    expect(far?.[0]?.message).not.toBe(near?.[0]?.message);
    expect(near?.[3]?.message.split('\n')[0]).toBe(
      `Type 'import("../one/c").C' is not assignable to type 'import("../two/c").C'.`,
    );
  });
});

function identified(message: string): string {
  return withoutLongTypes(message, (text) => text.replaceAll('/checkout/app/', ''));
}

describe('a message without the types a compiler could cut short', () => {
  const imported = (file: string) => `import("/checkout/app/${file}").C`;

  it('keeps a short type and one that names no absolute path', () => {
    const named = `${'long'.repeat(50)}<import("node:stream").Readable, ... 3 more ...>`;
    const message = `Type '${imported('a')}' is not assignable to type '${named}'.`;

    expect(identified(message)).toBe(message);
  });

  it('keeps a type that is cut or could be only through its first whole reference', () => {
    const long = `Map<${imported('a')}, ${'x'.repeat(100)}>`;
    const deep = `${imported(`${'folder/'.repeat(40)}a`)}, string]`;

    expect(identified(`Type 'Set<${imported('a')} | ...' is not 'string'.`)).toBe(
      `Type 'Set<${imported('a')}' is not 'string'.`,
    );
    expect(identified(`Type '${long}' is not 'string'.`)).toBe(
      `Type 'Map<${imported('a')}' is not 'string'.`,
    );
    expect(identified(`Type '[${deep}'.`)).toBe(`Type '[import("'.`);
    expect(identified(`Type '[import("C:/chec...'.\n  Next line.`)).toBe(
      `Type '[import("'.\n  Next line.`,
    );
  });

  it('does not take a rest parameter for a cut', () => {
    const message = `Type '(...args: ${imported('a')}[]) => void' is not 'string'.`;

    expect(identified(message)).toBe(message);
  });
});
