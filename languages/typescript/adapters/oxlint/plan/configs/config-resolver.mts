import path from 'node:path';
import { ESLint, type Linter } from 'eslint';
import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';
import { nativeConfigFlags } from '../../../lint-engine/compatibility/native-config.mts';
import { configKeyOf } from './config-key.mts';
import { defaultEntries } from './config-match.mts';
import { withRulesMerged } from './merged-rules.mts';
import {
  FRESH_MODULES_VARIABLE,
  metadataConfigModuleUrl,
} from '../../../../../../shared/processes/run-hosts/fresh-modules.mts';

type ConfigOf = (file: string) => Promise<unknown>;

function isFlatEntry(entry: unknown): entry is Linter.Config {
  return typeof entry === 'object' && entry !== null && !Array.isArray(entry);
}

function relativeTo(root: string, file: string) {
  return path.relative(root, path.resolve(root, file)).replaceAll(path.sep, '/');
}

type KeyOf = NonNullable<ReturnType<typeof configKeyOf>>;

function entriesOf(key: string, entries: readonly Linter.Config[]): Linter.Config[] {
  const indices = new Set(key.split(',').map(Number));
  return entries.filter((_entry, index) => indices.has(defaultEntries.length + index));
}

/** Asks for the configuration of one file of each key, and answers with it for the others. */
export function sharedByKey(
  keyOf: KeyOf,
  root: string,
  calculated: (file: string, key: string) => Promise<unknown>,
): ConfigOf {
  const known = new Map<string, Promise<unknown>>();
  return async (file) => {
    const key = keyOf(relativeTo(root, file));
    if (key === undefined) {
      return undefined;
    }
    const config = known.get(key) ?? calculated(file, key);
    known.set(key, config);
    return config;
  };
}

/** Thrown when the configuration can only be read by ESLint from its file, which a shared process would cache. */
export class SharedResolverRefused extends Error {}

/**
 * Reads the configuration of each file. In a process that serves several packages (`fresh` is the value of the
 * fresh-modules variable for this call), the configuration module is evaluated again for this call, and a
 * configuration ESLint would load from its file itself, from its own module cache, is refused.
 */
export async function configResolver(
  root: string,
  configPath: string,
  fresh?: string,
): Promise<ConfigOf> {
  const loaded: unknown = await import(
    metadataConfigModuleUrl(configPath, { [FRESH_MODULES_VARIABLE]: fresh })
  );
  const entries = listOf(fieldOf(loaded, 'default'));
  const keyOf = configKeyOf(entries);
  const flat = entries.filter(isFlatEntry);
  const perFile = keyOf === undefined || flat.length !== entries.length;
  if (perFile && fresh !== undefined && fresh !== '') {
    throw new SharedResolverRefused('ESLint reads this configuration from its file');
  }
  const flags = nativeConfigFlags(configPath);
  if (perFile) {
    const eslint = new ESLint({ cwd: root, flags, overrideConfigFile: configPath });
    return (file): Promise<unknown> => eslint.calculateConfigForFile(file);
  }
  return sharedByKey(keyOf, root, (file, key): Promise<unknown> => {
    const overrideConfig = withRulesMerged(entriesOf(key, flat));
    const eslint = new ESLint({ cwd: root, flags, overrideConfigFile: true, overrideConfig });
    return eslint.calculateConfigForFile(file);
  });
}
