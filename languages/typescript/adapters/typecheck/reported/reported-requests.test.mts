import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { typescriptApi } from '../../typed/typescript-program.mts';
import type { NativeDiagnostic, NativeProgram } from '../native-api.mts';
import { projectFiles } from './reported-files.mts';
import {
  checkedRequests,
  reportedFileNames,
  reportedPreEmitDiagnostics,
} from './reported-requests.mts';

const ts = typescriptApi();
const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-reported-requests-')));
const WRONG = 'export const align: number = "left";\n';

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function fakeProgram(names: readonly string[]): {
  readonly program: NativeProgram;
  readonly asked: unknown[];
} {
  const asked: unknown[] = [];
  const answer =
    (method: string) =>
    (files?: readonly string[]): readonly NativeDiagnostic[] => {
      asked.push([method, files]);
      return [];
    };
  const program: NativeProgram = {
    getSyntacticDiagnostics: answer('syntactic'),
    getGlobalDiagnostics: answer('global'),
    getBindDiagnostics: answer('bind'),
    getSemanticDiagnostics: answer('semantic'),
    getDeclarationDiagnostics: answer('declaration'),
    getConfigFileParsingDiagnostics: answer('config'),
    getProgramDiagnostics: answer('program'),
    getSourceFileNames: () => names,
  };
  return { program, asked };
}

async function askedFor(files: readonly string[] | undefined, declarations: boolean) {
  const { program, asked } = fakeProgram([]);
  const wanted = { files, emitsDeclarations: declarations, asksGlobals: true };
  for (const request of checkedRequests(program, wanted)) {
    await request();
  }
  return asked;
}

describe('the type check diagnostics requests', () => {
  it('name the kept files on every per-file request and none on the global one', async () => {
    expect(await askedFor(['/p/a.ts'], true)).toEqual([
      ['syntactic', ['/p/a.ts']],
      ['global', undefined],
      ['bind', ['/p/a.ts']],
      ['semantic', ['/p/a.ts']],
      ['declaration', ['/p/a.ts']],
    ]);
  });

  it('ask the whole program when no filter is given, and skip per-file requests with no kept file', async () => {
    expect(await askedFor(undefined, false)).toEqual([
      ['syntactic', undefined],
      ['global', undefined],
      ['bind', undefined],
      ['semantic', undefined],
    ]);
    expect(await askedFor([], false)).toEqual([['global', undefined]]);
  });

  it('ask the whole program when the compiler rejects a list of files', async () => {
    const { program, asked } = fakeProgram([]);
    const found: NativeDiagnostic = { pos: 0, end: 1, code: 2322, category: 1, text: 'wrong' };
    const older: NativeProgram = {
      ...program,
      getSemanticDiagnostics: (files) => {
        asked.push(['semantic', files]);
        if (files !== undefined) {
          throw new Error('api: invalid request: cannot unmarshal into Go api.DocumentIdentifier');
        }
        return [found];
      },
    };
    const wanted = { files: ['/p/a.ts'], emitsDeclarations: false, asksGlobals: false };
    const answers = await Promise.all(
      checkedRequests(older, wanted).map(async (request) => request()),
    );

    expect(answers).toEqual([[], [], [found]]);
    expect(asked.filter((entry) => Array.isArray(entry) && entry[0] === 'semantic')).toEqual([
      ['semantic', ['/p/a.ts']],
      ['semantic', undefined],
    ]);
  });

  it('fail with both reasons when the whole program request fails too', async () => {
    const { program } = fakeProgram([]);
    const broken: NativeProgram = {
      ...program,
      getSyntacticDiagnostics: (files) =>
        Promise.reject(new Error(files === undefined ? 'connection closed' : 'the compiler ended')),
    };
    const wanted = { files: ['/p/a.ts'], emitsDeclarations: false, asksGlobals: false };
    const [syntactic] = checkedRequests(broken, wanted);

    await expect(async () => syntactic?.()).rejects.toThrow(
      "connection closed (the request for the package's files failed first: the compiler ended)",
    );
  });

  it('leave out the global request when nothing needs it', () => {
    const { program } = fakeProgram([]);
    const wanted = { files: [], emitsDeclarations: false, asksGlobals: false };
    expect(checkedRequests(program, wanted)).toHaveLength(3);
  });

  it('keep the program files the filter reports', async () => {
    const { program } = fakeProgram(['/p/a.ts', '/q/b.ts']);
    expect(await reportedFileNames(program, (name) => name.startsWith('/p/'))).toEqual(['/p/a.ts']);
    expect(await reportedFileNames(program, undefined)).toBeUndefined();
  });
});

describe('the TypeScript 6 pre-emit diagnostics of the reported files', () => {
  it('match the whole program diagnostics in the reported folder', () => {
    for (const folder of ['app', 'sibling']) {
      mkdirSync(path.join(root, folder));
    }
    writeFileSync(path.join(root, 'app/own.ts'), `import '../sibling/other';\n${WRONG}`);
    writeFileSync(path.join(root, 'sibling/other.ts'), WRONG);
    const options = {
      noEmit: true,
      strict: true,
      declaration: true,
      types: [],
      lib: ['lib.es2022.d.ts'],
    };
    const program = ts.createProgram([path.join(root, 'app/own.ts')], options);
    const reportsFile = projectFiles(path.join(root, 'app'));
    const located = (diagnostics: readonly { file?: { fileName: string } | undefined }[]) =>
      diagnostics.map(({ file }) => file?.fileName);
    const whole = ts
      .getPreEmitDiagnostics(program)
      .filter(({ file }) => file === undefined || reportsFile(file.fileName));
    const reported = reportedPreEmitDiagnostics(ts, program, reportsFile);
    expect(located(reported)).toEqual(located(whole));
    expect(located(reported)).toEqual([path.join(root, 'app/own.ts')]);
    expect(located(reportedPreEmitDiagnostics(ts, program, undefined))).toContain(
      path.join(root, 'sibling/other.ts'),
    );
  });
});
