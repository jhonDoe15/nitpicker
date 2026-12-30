import path from 'node:path';
import { createHash } from 'node:crypto';
import { importClosure, unchangingImportClosure } from '../../../../shared/import-closure.mts';

const packageRoot = path.resolve(import.meta.dirname, '../../../..');

type ClosureOf = (relativePaths: readonly string[], root: string) => Map<string, string>;

function onceByKey<Value>(): (key: string, create: () => Value) => Value {
  const known = new Map<string, Value>();
  return (key, create) => {
    const found = known.get(key);
    if (found !== undefined) {
      return found;
    }
    const created = create();
    known.set(key, created);
    return created;
  };
}

const packageClosure = onceByKey<Map<string, string>>();
const packageFiles = unchangingImportClosure(packageRoot);
function packageFilesOf(relativePaths: readonly string[]): Map<string, string> {
  return packageFiles(relativePaths);
}

function closureContents(
  relativePaths: readonly string[],
  root: string,
  closureOf: ClosureOf,
): Map<string, string> {
  if (root !== packageRoot) {
    return closureOf(relativePaths, root);
  }
  const read = closureOf === importClosure ? packageFilesOf : closureOf;
  return packageClosure(relativePaths.join('\0'), () => read(relativePaths, root));
}

const packageHashes = onceByKey<string>();

export function hashFiles(
  relativePaths: readonly string[],
  configurationValues: readonly string[] = [],
  { root = packageRoot, closureOf = importClosure }: { root?: string; closureOf?: ClosureOf } = {},
): string {
  if (root !== packageRoot || closureOf !== importClosure) {
    return hashContents(closureContents(relativePaths, root, closureOf), configurationValues);
  }
  const key = JSON.stringify([relativePaths, configurationValues]);
  return packageHashes(key, () =>
    hashContents(closureContents(relativePaths, root, closureOf), configurationValues),
  );
}

function byPath([left]: [string, string], [right]: [string, string]): number {
  return left < right ? -1 : 1;
}

const contentDigests = onceByKey<string>();

function digestOf(content: string): string {
  return contentDigests(content, () => createHash('sha256').update(content).digest('hex'));
}

function hashContents(
  contents: ReadonlyMap<string, string>,
  configurationValues: readonly string[],
): string {
  const hash = createHash('sha256');
  for (const [relativePath, content] of [...contents].sort(byPath)) {
    hash.update(relativePath);
    hash.update('\0');
    hash.update(digestOf(content));
    hash.update('\0');
  }
  for (const configurationValue of [...new Set(configurationValues)].sort()) {
    hash.update(configurationValue);
    hash.update('\0');
  }
  return hash.digest('hex');
}
