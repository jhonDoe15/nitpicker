import type TypeScript from 'typescript';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { typescriptApi } from '../../typed/typescript-program.mts';

const ES2018 = 5;
const ES_NEXT = 99;
const MODERN_LIB = /^lib\.(?:es20(?:1[89]|[2-9]\d)|esnext)(?:\.full)?\.d\.ts$/u;
const DISPOSABLE_LIB = /^lib\.esnext(?:\.full|\.disposable)?\.d\.ts$/u;
const SOURCE = /\.[cm]?[jt]sx?$/u;
const DECLARATION = /\.d\.[cm]?ts$/u;
function libraryMatches(lib: unknown, pattern: RegExp): boolean | undefined {
  if (!Array.isArray(lib)) {
    return undefined;
  }
  return lib.some((entry) => typeof entry === 'string' && pattern.test(path.basename(entry)));
}

function holdsSource(fileName: string): boolean {
  return !fileName.startsWith('bundled:') && SOURCE.test(fileName) && !DECLARATION.test(fileName);
}

function decoded(bytes: Buffer): string {
  const [first, second] = bytes;
  const wide =
    first === 0xff && second === 0xfe
      ? 'utf-16le'
      : first === 0xfe && second === 0xff
        ? 'utf-16be'
        : 'utf-8';
  return new TextDecoder(wide).decode(bytes);
}

function hasUsing(ts: typeof TypeScript, node: TypeScript.Node): boolean {
  if (ts.isVariableDeclarationList(node) && (node.flags & ts.NodeFlags.Using) !== 0) {
    return true;
  }
  return ts.forEachChild(node, (child) => hasUsing(ts, child) || undefined) === true;
}

async function declaresUsing(fileName: string): Promise<boolean> {
  try {
    const text = decoded(await readFile(fileName));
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

async function needsGlobalDiagnostics(
  options: Readonly<Record<string, unknown>>,
  fileNames: readonly string[],
): Promise<boolean> {
  const { lib, noLib, libReplacement, target } = options;
  const version = typeof target === 'number' ? target : undefined;
  const modern = libraryMatches(lib, MODERN_LIB) ?? (version === undefined || version >= ES2018);
  if (noLib === true || libReplacement === true || !modern) {
    return true;
  }
  if (libraryMatches(lib, DISPOSABLE_LIB) ?? version === ES_NEXT) {
    return false;
  }
  for (const fileName of fileNames) {
    if (holdsSource(fileName) && (await declaresUsing(fileName))) {
      return true;
    }
  }
  return false;
}
