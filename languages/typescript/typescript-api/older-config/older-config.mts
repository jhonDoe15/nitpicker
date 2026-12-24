import type TypeScript from 'typescript';
import { fieldsOf, listOf } from '../../../../shared/values/readers.mts';

type Fields = Readonly<Record<string, unknown>>;

type ConfigPlace = {
  readonly directory: string;
  readonly configPath?: string;
  readonly added?: TypeScript.CompilerOptions;
  readonly readDirectory?: TypeScript.ParseConfigHost['readDirectory'];
};

const ADDED_OPTIONS = new Set([
  'checkers',
  'deduplicatePackages',
  'disableDynamicImportExtensionRewriting',
  'pprofDir',
  'quiet',
  'singleThreaded',
]);
const ADDED_TARGETS = new Set(['es2026']);
const ADDED_LIBS = new Set([
  'es2026',
  'es2026.array',
  'es2026.collection',
  'es2026.error',
  'es2026.iterator',
  'es2026.json',
  'es2026.math',
  'es2026.typedarrays',
  'esnext.modulesource',
]);
const NEWEST_EDITION = 'esnext';

function olderEdition(value: unknown, added: ReadonlySet<string>): unknown {
  return typeof value === 'string' && added.has(value.toLowerCase()) ? NEWEST_EDITION : value;
}

function olderValue(name: string, value: unknown): unknown {
  if (name === 'target') {
    return olderEdition(value, ADDED_TARGETS);
  }
  if (name !== 'lib' || !Array.isArray(value)) {
    return value;
  }
  const libs = listOf(value);
  const older = libs.map((lib) => olderEdition(lib, ADDED_LIBS));
  return older.every((lib, index) => lib === libs[index]) ? value : [...new Set(older)];
}

export function olderOptions(options: Fields): Fields {
  const entries = Object.entries(options);
  const older = entries
    .filter(([name]) => !ADDED_OPTIONS.has(name))
    .map(([name, value]) => [name, olderValue(name, value)] as const);
  const unchanged =
    older.length === entries.length && older.every(([name, value]) => value === options[name]);
  return unchanged ? options : Object.fromEntries(older);
}

function olderConfig(config: unknown): unknown {
  const fields = fieldsOf(config);
  const options = fieldsOf(fields['compilerOptions']);
  const older = olderOptions(options);
  return older === options ? config : { ...fields, compilerOptions: older };
}

function olderText(ts: typeof TypeScript, file: string, text: string | undefined) {
  if (text === undefined) {
    return undefined;
  }
  const read: { readonly config?: unknown; readonly error?: unknown } =
    ts.parseConfigFileTextToJson(file, text);
  const older = olderConfig(read.config);
  return read.error !== undefined || older === read.config ? text : JSON.stringify(older);
}

export function parsedByOlderApi(
  ts: typeof TypeScript,
  config: unknown,
  { directory, configPath, added, readDirectory }: ConfigPlace,
): TypeScript.ParsedCommandLine {
  const host = {
    ...ts.sys,
    ...(readDirectory === undefined ? {} : { readDirectory }),
    readFile: (file: string) => olderText(ts, file, ts.sys.readFile(file)),
  };
  return ts.parseJsonConfigFileContent(olderConfig(config), host, directory, added, configPath);
}
