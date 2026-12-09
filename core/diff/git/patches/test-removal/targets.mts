import path from 'node:path';
import { aliasTestOf, importedTargets, type AliasTest } from './import-targets.mts';
import { followsImports, sameLanguageTargetsOf } from './language-targets.mts';

const TEST_DATA =
  /\.(?:json|jsonc|json5|snap|txt|md|ya?ml|csv|tsv|xml|html|svg|png|jpe?g|gif|sql)$/iu;
const MAX_FILES = 4096;
const MAX_DEPTH = 32;
const CONFIG_NAMES = ['tsconfig.json', 'jsconfig.json'];

type BaseTree = {
  readonly project: string;
  readonly files: ReadonlySet<string>;
  readonly read: (files: readonly string[]) => ReadonlyMap<string, string>;
};

function configFor(file: string, files: ReadonlySet<string>): string | undefined {
  const directories = [path.posix.dirname(file)];
  for (const directory of directories) {
    const config = CONFIG_NAMES.map((name) => path.posix.join(directory, name)).find((candidate) =>
      files.has(candidate),
    );
    if (config !== undefined || directory === '.') {
      return config;
    }
    directories.push(path.posix.dirname(directory));
  }
  return undefined;
}

type ImportBatch = {
  readonly files: readonly string[];
  readonly tests: ReadonlySet<string>;
  readonly configs: Map<string, AliasTest>;
};

type CoverageScope = {
  readonly targets: Set<string>;
  readonly visited: Set<string>;
};

function unreadConfigs(
  files: readonly { config: string | undefined }[],
  configs: ReadonlyMap<string, AliasTest>,
): Set<string> {
  const unread = new Set<string>();
  for (const { config } of files) {
    if (config !== undefined && !configs.has(config)) {
      unread.add(config);
    }
  }
  return unread;
}

function importsOfFile(
  { file, config }: { file: string; config: string | undefined },
  {
    texts,
    tests,
    configs,
  }: Pick<ImportBatch, 'tests' | 'configs'> & { readonly texts: ReadonlyMap<string, string> },
  tree: BaseTree,
): string[] | undefined {
  const text = texts.get(file);
  const isAlias = config === undefined ? undefined : configs.get(config);
  const imports =
    text === undefined ? undefined : importedTargets(file, text, { ...tree, isAlias });
  return imports === undefined || (tests.has(file) && imports.length === 0) ? undefined : imports;
}

function importsForBatch(batch: ImportBatch, tree: BaseTree): string[] | undefined {
  const { files, configs } = batch;
  const active = files.map((file) => ({ file, config: configFor(file, tree.files) }));
  const unread = unreadConfigs(active, configs);
  const texts = tree.read([...files, ...unread]);
  for (const config of unread) {
    configs.set(config, aliasTestOf(texts.get(config)));
  }
  const imported: string[] = [];
  const context = { ...batch, texts };
  for (const entry of active) {
    const imports = importsOfFile(entry, context, tree);
    if (imports === undefined) {
      return undefined;
    }
    for (const target of imports) {
      imported.push(target);
    }
  }
  return imported;
}

function nextBatch(
  imports: readonly string[],
  prefixLength: number,
  { targets, visited }: CoverageScope,
): string[] {
  const pending: string[] = [];
  for (const target of imports) {
    targets.add(target.slice(prefixLength));
    if (visited.has(target) || TEST_DATA.test(target)) {
      continue;
    }
    visited.add(target);
    pending.push(target);
  }
  return pending;
}

function startingScope(
  testFiles: readonly string[],
  tree: BaseTree,
): { readonly tests: ReadonlySet<string>; readonly scope: CoverageScope } | undefined {
  const removed = testFiles.filter((file) => !TEST_DATA.test(file));
  const tests = new Set(removed.filter(followsImports));
  const otherLanguages = sameLanguageTargetsOf(
    removed.filter((file) => !followsImports(file)),
    tree,
  );
  return otherLanguages === undefined
    ? undefined
    : { tests, scope: { targets: otherLanguages, visited: new Set(tests) } };
}

export function removedTestTargetsOf(
  testFiles: readonly string[],
  tree: BaseTree,
): ReadonlySet<string> | undefined {
  const start = startingScope(testFiles, tree);
  if (start === undefined) {
    return undefined;
  }
  const { tests, scope } = start;
  const configs = new Map<string, AliasTest>();
  const batches = tests.size === 0 ? [] : [[...tests]];
  const prefixLength = tree.project === '' ? 0 : tree.project.length + 1;
  for (const files of batches) {
    const pending = followedBatch({ files, tests, configs }, tree, {
      prefixLength,
      scope,
      depth: batches.length,
    });
    if (pending === undefined) {
      return undefined;
    }
    if (pending.length > 0) {
      batches.push(pending);
    }
  }
  return scope.targets;
}

function followedBatch(
  batch: ImportBatch,
  tree: BaseTree,
  {
    prefixLength,
    scope,
    depth,
  }: { readonly prefixLength: number; readonly scope: CoverageScope; readonly depth: number },
): string[] | undefined {
  if (depth > MAX_DEPTH || scope.visited.size > MAX_FILES) {
    return undefined;
  }
  const imports = importsForBatch(batch, tree);
  return imports === undefined ? undefined : nextBatch(imports, prefixLength, scope);
}
