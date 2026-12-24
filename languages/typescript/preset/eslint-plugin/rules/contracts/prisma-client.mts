import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { isStrictlyInside } from '../../../../../../shared/filesystem.mts';
import { readStamped as untypedReadStamped } from '../../../modules/stamped-file-cache.mts';
import type { StampedCache } from '../../../modules/stamped-file-cache.mts';

export type { StampedCache } from '../../../modules/stamped-file-cache.mts';

export const readStamped: <Value>(
  cache: StampedCache<Value>,
  file: string,
  read: (file: string) => Value,
) => Value | undefined = untypedReadStamped;

const PRISMA_FOLDER = 'prisma';
const SCHEMA_ENDING = '.prisma';
const SCHEMA = 'schema.prisma';
const SCHEMA_FILES = [path.join(PRISMA_FOLDER, SCHEMA), SCHEMA];
const SCHEMA_FOLDER = path.join(PRISMA_FOLDER, 'schema');
const CLIENT_ENTRIES = ['index.d.ts', 'client.d.ts', 'client.ts'];
const CLIENT_DEPTH = 2;
const CLIENT_PROVIDERS = new Set<string | undefined>(['prisma-client-js', 'prisma-client']);
const GENERATOR = /generator\s+\w+\s*\{([^}]*)\}/gu;
const PROVIDER = /provider\s*=\s*"([^"]+)"/u;
const OUTPUT = /output\s*=\s*"([^"]+)"/u;

const STRICT_UNDEFINED = /^[^/\n]*previewFeatures\s*=\s*\[[^\]]*"strictUndefinedChecks"/mu;
const MANIFEST = 'package.json';
const SCHEMA_SETTING = /"prisma"\s*:\s*\{[^}]*"schema"\s*:\s*"([^"]+)"/u;

const schemaOutputs: StampedCache<string[]> = new Map();
const splitSchemas: StampedCache<string[]> = new Map();

function childPath(directory: string, name: string): string | undefined {
  const base = path.resolve(directory);
  const child = path.resolve(base, name);
  if (!child.startsWith(`${base}${path.sep}`)) {
    return undefined;
  }
  return child;
}

function generatorOutputs(file: string): string[] {
  const outputs: string[] = [];
  for (const [, body = ''] of readFileSync(file, 'utf8').matchAll(GENERATOR)) {
    const provider = PROVIDER.exec(body)?.[1];
    const output = OUTPUT.exec(body)?.[1];
    if (CLIENT_PROVIDERS.has(provider) && output !== undefined) {
      outputs.push(path.resolve(path.dirname(file), output));
    }
  }
  return outputs;
}

function prismaFilesIn(folder: string): string[] {
  return readdirSync(folder)
    .filter((name) => name.endsWith(SCHEMA_ENDING))
    .map((name) => path.join(folder, name));
}

function schemaFiles(directory: string): string[] {
  const folder = childPath(directory, SCHEMA_FOLDER);
  const split = folder === undefined ? undefined : readStamped(splitSchemas, folder, prismaFilesIn);
  const single = SCHEMA_FILES.map((name) => childPath(directory, name));
  return [...single, ...(split ?? [])].filter((file) => file !== undefined);
}

function outputsOf(directory: string): string[] {
  return schemaFiles(directory).flatMap(
    (file) => readStamped(schemaOutputs, file, generatorOutputs) ?? [],
  );
}

function hasChild(directory: string, name: string): boolean {
  const file = childPath(directory, name);
  return file !== undefined && existsSync(file);
}

function isClientDirectory(directory: string): boolean {
  return hasChild(directory, SCHEMA) && CLIENT_ENTRIES.some((name) => hasChild(directory, name));
}

function ancestors(fileName: string): string[] {
  const parts = path.dirname(fileName).split(path.sep);
  return parts.map((_, index) => parts.slice(0, index + 1).join(path.sep) || path.sep).reverse();
}

export function isGeneratedPrismaClient(fileName: string): boolean {
  const directories = ancestors(path.resolve(fileName));
  return (
    directories.slice(0, CLIENT_DEPTH).some((directory) => isClientDirectory(directory)) ||
    directories.some((directory) =>
      outputsOf(directory).some((output) => isStrictlyInside(output, fileName)),
    )
  );
}

const projectSchemas: StampedCache<string[]> = new Map();
const namedSchemas: StampedCache<string[]> = new Map();

function schemasUnder(folder: string): string[] {
  if (statSync(folder, { throwIfNoEntry: false })?.isDirectory() !== true) {
    return [];
  }
  return readdirSync(folder, { recursive: true, encoding: 'utf8' })
    .filter((name) => name.endsWith(SCHEMA_ENDING))
    .map((name) => path.join(folder, name));
}

function schemaNamedIn(manifest: string): string[] {
  const named = SCHEMA_SETTING.exec(readFileSync(manifest, 'utf8'))?.[1];
  if (named === undefined) {
    return [];
  }
  const target = path.resolve(path.dirname(manifest), named);
  return named.endsWith(SCHEMA_ENDING) ? [target] : schemasUnder(target);
}

const SCHEMA_SEARCHES = [
  { name: PRISMA_FOLDER, cache: projectSchemas, read: schemasUnder },
  { name: MANIFEST, cache: namedSchemas, read: schemaNamedIn },
];

function projectSchemasOf(directory: string): string[] {
  return SCHEMA_SEARCHES.flatMap(({ name, cache, read }) => {
    const file = childPath(directory, name);
    return file === undefined ? [] : (readStamped(cache, file, read) ?? []);
  });
}

export function prismaSchemasFor(fileName: string, clientFile: string | undefined): string[] {
  const beside = clientFile === undefined ? [] : ancestors(path.resolve(clientFile));
  const generated = beside
    .slice(0, CLIENT_DEPTH)
    .map((directory) => childPath(directory, SCHEMA))
    .filter((file) => file !== undefined);
  const above = [...beside, ...ancestors(path.resolve(fileName))].flatMap((directory) => [
    ...schemaFiles(directory),
    ...projectSchemasOf(directory),
  ]);
  return [...new Set([...generated, ...above])].filter((file) => existsSync(file));
}

const strictSchemas: StampedCache<{ readonly strict: boolean }> = new Map();

export function hasStrictUndefined(schema: string): boolean {
  const read = readStamped(strictSchemas, schema, (file) => ({
    strict: STRICT_UNDEFINED.test(readFileSync(file, 'utf8')),
  }));
  return read?.strict === true;
}
