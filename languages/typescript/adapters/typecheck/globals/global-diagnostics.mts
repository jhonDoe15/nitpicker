import { readFile } from 'node:fs/promises';
import path from 'node:path';

const ES2018 = 5;
const ES_NEXT = 99;
const MODERN_LIB = /^lib\.(?:es20(?:1[89]|[2-9]\d)|esnext)(?:\.full)?\.d\.ts$/u;
const DISPOSABLE_LIB = /^lib\.esnext(?:\.full|\.disposable)?\.d\.ts$/u;
const SOURCE = /\.[cm]?[jt]sx?$/u;
const DECLARATION = /\.d\.[cm]?ts$/u;
const USING_FORMS = [
  String.raw`\busing(?:\s|\/\*[^]*?\*\/)+[$_\p{ID_Start}][$\p{ID_Continue}]*\s*[=:]`,
  String.raw`\(\s*(?:await\s+)?using\s+[$\p{ID_Continue}]+\s+of\b`,
];
const USING = new RegExp(USING_FORMS.join('|'), 'u');

function libraryMatches(lib: unknown, pattern: RegExp): boolean | undefined {
  if (!Array.isArray(lib)) {
    return undefined;
  }
  return lib.some((entry) => typeof entry === 'string' && pattern.test(path.basename(entry)));
}

async function declaresUsing(fileName: string): Promise<boolean> {
  try {
    return USING.test(await readFile(fileName, 'utf8'));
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
    if (SOURCE.test(fileName) && !DECLARATION.test(fileName) && (await declaresUsing(fileName))) {
      return true;
    }
  }
  return false;
}
