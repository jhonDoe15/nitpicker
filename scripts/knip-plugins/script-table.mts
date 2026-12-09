import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { isPlainObject, listOf } from '../../shared/values/readers.mts';

type PluginArgsRow = {
  readonly plugin: string;
  readonly positional: boolean;
  readonly nodeImportArgs: boolean;
  readonly resolve: readonly string[];
  readonly boolean: readonly string[];
  readonly string: readonly string[];
  readonly alias: readonly (readonly [string, readonly string[]])[];
  readonly config: unknown;
  readonly args: string | null;
  readonly fromArgs: unknown;
  readonly resolveInputs: string | null;
};

export type ScriptTable = {
  readonly binaries: Readonly<Record<string, PluginArgsRow>>;
  readonly managerCommands: Readonly<Record<string, readonly string[]>>;
  readonly sources: Readonly<Record<string, string>>;
};

type KnipArgs = Readonly<Record<string, unknown>>;

const DIGEST_LENGTH = 16;
const MANAGERS = ['pnpm', 'yarn', 'bun', 'nub'];
const SOURCES = [
  'binaries/bash-parser.js',
  'binaries/fallback.js',
  'binaries/index.js',
  'binaries/plugins.js',
  'binaries/util.js',
  'binaries/resolvers/bun.js',
  'binaries/resolvers/bunx.js',
  'binaries/resolvers/find.js',
  'binaries/resolvers/index.js',
  'binaries/resolvers/npm.js',
  'binaries/resolvers/npx.js',
  'binaries/resolvers/nub.js',
  'binaries/resolvers/pnpm.js',
  'binaries/resolvers/pnpx.js',
  'binaries/resolvers/yarn.js',
  'manifest/helpers.js',
  'util/input.js',
  'util/modules.js',
  'util/parse-args.js',
  'util/scripts.js',
  'plugins/biome/index.js',
  'plugins/borp/index.js',
  'plugins/changesets/index.js',
  'plugins/lint-staged/index.js',
  'plugins/nest/index.js',
  'plugins/prettier/index.js',
  'plugins/typescript/index.js',
  'util/array.js',
  'util/fs.js',
  'util/loader.js',
  'util/object.js',
  'util/plugin.js',
  'plugins/eslint/helpers.js',
  'plugins/mocha/index.js',
  'plugins/next/index.js',
  'plugins/prisma/index.js',
  'plugins/react-email/index.js',
  'plugins/tsdown/index.js',
  'plugins/vitest/helpers.js',
];

function digest(text: string): string {
  return createHash('sha256').update(text).digest('hex').slice(0, DIGEST_LENGTH);
}

function functionDigest(value: unknown): string | null {
  return typeof value === 'function' ? `fn:${digest(value.toString())}` : null;
}

function texts(value: unknown): string[] {
  return Array.isArray(value) ? value.map(String) : [];
}

function aliasOf(value: unknown): [string, string[]][] {
  if (typeof value !== 'object' || value === null) {
    return [];
  }
  return Object.entries(value).map(([key, names]) => [key, [names].flat().map(String)]);
}

function configOf(value: unknown): unknown {
  if (value === true) {
    return true;
  }
  if (!Array.isArray(value)) {
    return false;
  }
  return value.map((item: unknown) =>
    Array.isArray(item) ? [String(item[0]), functionDigest(item[1])] : String(item),
  );
}

function fromArgsOf(value: unknown): unknown {
  return Array.isArray(value) ? value.map(String) : functionDigest(value);
}

const KNOWN_KEYS = new Set([
  'binaries',
  'positional',
  'nodeImportArgs',
  'resolve',
  'boolean',
  'string',
  'alias',
  'config',
  'args',
  'fromArgs',
  'resolveInputs',
]);

function rowOf(plugin: string, args: KnipArgs): PluginArgsRow {
  const unknown = Object.keys(args).filter((key) => !KNOWN_KEYS.has(key));
  if (unknown.length > 0) {
    throw new Error(
      `knip plugin ${plugin} has script args this table does not read: ${unknown.join(', ')}`,
    );
  }
  return {
    plugin,
    positional: args['positional'] === true,
    nodeImportArgs: args['nodeImportArgs'] === true,
    resolve: texts(args['resolve']),
    boolean: texts(args['boolean']),
    string: texts(args['string']),
    alias: aliasOf(args['alias']),
    config: configOf(args['config']),
    args: functionDigest(args['args']),
    fromArgs: fromArgsOf(args['fromArgs']),
    resolveInputs: functionDigest(args['resolveInputs']),
  };
}

function knipFile(distDir: string, relative: string): string {
  const full = path.resolve(distDir, relative);
  if (!full.startsWith(distDir + path.sep)) {
    throw new Error(`${relative} is outside the knip package`);
  }
  return full;
}

function managerCommands(distDir: string, manager: string): string[] {
  const source = readFileSync(knipFile(distDir, `binaries/resolvers/${manager}.js`), 'utf8');
  const list = /const commands = (?:new Set\()?\[([^\]]*)\]/.exec(source)?.[1] ?? '';
  return [...list.matchAll(/'([^']*)'/g)].map((match) => match[1] ?? '');
}

function pluginArgsEntries(loaded: unknown): [string, string, KnipArgs][] {
  const map = isPlainObject(loaded) ? loaded['pluginArgsMap'] : undefined;
  if (!(map instanceof Map)) {
    throw new Error('knip exports no pluginArgsMap');
  }
  const entries: Iterable<[unknown, unknown]> = map;
  return [...entries].map(([binary, value]) => {
    const [plugin, args] = listOf(value);
    if (typeof binary !== 'string' || typeof plugin !== 'string' || !isPlainObject(args)) {
      throw new Error(`knip has a malformed script args entry for ${String(binary)}`);
    }
    return [binary, plugin, args];
  });
}

async function sourceDigests(distDir: string): Promise<Record<string, string>> {
  const digests = await Promise.all(
    SOURCES.map(async (file) => digest(await readFile(knipFile(distDir, file), 'utf8'))),
  );
  const table: Record<string, string> = {};
  for (const [index, file] of SOURCES.entries()) {
    table[file] = digests[index] ?? '';
  }
  return table;
}

export async function scriptTable(): Promise<ScriptTable> {
  const distDir = path.dirname(createRequire(import.meta.url).resolve('knip'));
  const pluginsModule = pathToFileURL(path.join(distDir, 'plugins.js')).href;
  const loaded: unknown = await import(pluginsModule);
  const binaries = Object.fromEntries(
    pluginArgsEntries(loaded).map(([binary, plugin, args]) => [binary, rowOf(plugin, args)]),
  );
  const commands = Object.fromEntries(
    MANAGERS.map((manager) => [manager, managerCommands(distDir, manager)]),
  );
  return { binaries, managerCommands: commands, sources: await sourceDigests(distDir) };
}

export const SCRIPT_TABLE_FILE = path.resolve(
  import.meta.dirname,
  '../../engine/src/typescript/knip/scripts/table/args.json',
);

function lines(record: Readonly<Record<string, unknown>>): string {
  return Object.entries(record)
    .map(([key, value]) => `${JSON.stringify(key)}:${JSON.stringify(value)}`)
    .join(',\n');
}

export function scriptTableText(table: ScriptTable): string {
  return [
    `{"binaries":{\n${lines(table.binaries)}\n},`,
    `"managerCommands":{\n${lines(table.managerCommands)}\n},`,
    `"sources":{\n${lines(table.sources)}\n}}\n`,
  ].join('\n');
}
