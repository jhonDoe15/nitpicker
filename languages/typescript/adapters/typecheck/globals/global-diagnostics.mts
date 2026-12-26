import type TypeScript from 'typescript';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { decodedText } from '../../../../../shared/source-text/encoding/marked-text.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { CODE_FILE, DECLARATION_FILE } from '../../../../../shared/patterns/file-patterns.mts';

const ES2018 = 5;
const ES_NEXT = 99;
const MODERN_LIB = /^lib\.(?:es20(?:1[89]|[2-9]\d)|esnext)(?:\.full)?\.d\.ts$/u;
const DISPOSABLE_LIB = /^lib\.esnext(?:\.full|\.disposable)?\.d\.ts$/u;

function libraryMatches(lib: unknown, pattern: RegExp, unlisted: boolean): boolean {
  if (!Array.isArray(lib)) {
    return unlisted;
  }
  return lib.some((entry) => typeof entry === 'string' && pattern.test(path.basename(entry)));
}

function holdsSource(fileName: string): boolean {
  return (
    !fileName.startsWith('bundled:') && CODE_FILE.test(fileName) && !DECLARATION_FILE.test(fileName)
  );
}

function hasUsing(ts: typeof TypeScript, node: TypeScript.Node): boolean {
  const pending: TypeScript.Node[] = [node];
  for (const current of pending) {
    if (ts.isVariableDeclarationList(current) && (current.flags & ts.NodeFlags.Using) !== 0) {
      return true;
    }
    ts.forEachChild(current, (child) => {
      pending.push(child);
    });
  }
  return false;
}

async function declaresUsing(fileName: string): Promise<boolean> {
  try {
    const text = decodedText(await readFile(fileName));
    if (!text.includes('using')) {
      return false;
    }
    const ts = typescriptApi();
    return hasUsing(ts, ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest));
  } catch {
    return true;
  }
}

type Narrowed = {
  readonly files: readonly string[] | undefined;
  readonly program: {
    readonly getSourceFileNames: () => readonly string[] | Promise<readonly string[]>;
  };
};

export async function asksGlobalDiagnostics(
  options: Readonly<Record<string, unknown>>,
  { files, program }: Narrowed,
): Promise<boolean> {
  return files === undefined || needsGlobalDiagnostics(options, await program.getSourceFileNames());
}

function lacksModernLibrary(
  { lib, noLib, libReplacement }: Readonly<Record<string, unknown>>,
  version: number | undefined,
): boolean {
  const modern = libraryMatches(lib, MODERN_LIB, version === undefined || version >= ES2018);
  return noLib === true || libReplacement === true || !modern;
}

async function needsGlobalDiagnostics(
  options: Readonly<Record<string, unknown>>,
  fileNames: readonly string[],
): Promise<boolean> {
  const { lib, target } = options;
  const version = typeof target === 'number' ? target : undefined;
  if (lacksModernLibrary(options, version)) {
    return true;
  }
  if (libraryMatches(lib, DISPOSABLE_LIB, version === ES_NEXT)) {
    return false;
  }
  for (const fileName of fileNames) {
    if (holdsSource(fileName) && (await declaresUsing(fileName))) {
      return true;
    }
  }
  return false;
}
