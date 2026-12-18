import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { resolveLayout } from '../../../preset/layout.mts';
import { isReportedDiagnostic } from './diagnostic-filter.mts';

const ts = typescriptApi();
const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-reported-diagnostics-')));
const WRONG = 'export const align: number = "left";\n';

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function filterOf(generatedFiles: string[] = []) {
  return {
    layout: resolveLayout({}, [], { generatedFiles }),
    contextOnly: new Set<string>(),
    projectRoot: root,
    isUntypedGlobal: () => false,
  };
}

function reportedFiles(files: Readonly<Record<string, string>>, generatedFiles: string[] = []) {
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  const names = Object.keys(files).map((file) => path.join(root, file));
  const program = ts.createProgram(names, {
    noEmit: true,
    noLib: true,
    types: [],
    allowJs: true,
    checkJs: true,
    strict: true,
  });
  const filter = filterOf(generatedFiles);
  return [
    ...new Set(
      names
        .flatMap((name) => ts.getPreEmitDiagnostics(program, program.getSourceFile(name)))
        .filter((diagnostic) => diagnostic.file !== undefined)
        .filter((diagnostic) => isReportedDiagnostic(diagnostic, filter))
        .map((diagnostic) => path.relative(root, String(diagnostic.file?.fileName))),
    ),
  ].toSorted();
}

describe('type check diagnostics the gate reports', () => {
  it('leave out files that carry a generator marker, and keep the same code elsewhere', () => {
    expect(
      reportedFiles({ 'src/api.generated.ts': WRONG, 'src/align.ts': WRONG }, [
        'src/api.generated.ts',
      ]),
    ).toEqual(['src/align.ts']);
  });

  it('leave out JavaScript fixtures and bundles, and keep TypeScript fixtures', () => {
    const untyped = 'export function f(a) { return a; }\n';
    expect(
      reportedFiles({
        'fixtures/page.js': untyped,
        'src/case.test/actual.js': untyped,
        'tests/dist.bundle.js': untyped,
        'fixtures/typed.ts': WRONG,
      }),
    ).toEqual(['fixtures/typed.ts']);
  });

  it('keep the diagnostics that belong to no file', () => {
    const diagnostic = {
      file: undefined,
      start: undefined,
      length: undefined,
      messageText: 'Cannot find type definition file for node.',
      category: ts.DiagnosticCategory.Error,
      code: 2688,
    };
    expect(isReportedDiagnostic(diagnostic, filterOf())).toBe(true);
  });

  it('leave out the diagnostics of files outside the project', () => {
    const file = ts.createSourceFile('/elsewhere/other.ts', WRONG, ts.ScriptTarget.Latest);
    const diagnostic = {
      file,
      start: 0,
      length: 1,
      messageText: 'Type error.',
      category: ts.DiagnosticCategory.Error,
      code: 2322,
    };
    expect(isReportedDiagnostic(diagnostic, filterOf())).toBe(false);
  });
});
