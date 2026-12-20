import path from 'node:path';
import { ESLint, type Linter } from 'eslint';
import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';
import { nativeConfigFlags } from '../../../lint-engine/compatibility/native-config.mts';
import { configKeyOf } from './config-key.mts';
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
  const eslint = new ESLint({
    cwd: root,
    flags: nativeConfigFlags(configPath),
    ...(perFile
      ? { overrideConfigFile: configPath }
      : { overrideConfigFile: true, overrideConfig: flat }),
  });
  async function calculated(file: string): Promise<unknown> {
    const config: unknown = await eslint.calculateConfigForFile(file);
    return config;
  }
  if (perFile) {
    return calculated;
  }
  const known = new Map<string, Promise<unknown>>();
  return async (file) => {
    const key = keyOf(relativeTo(root, file));
    if (key === undefined) {
      return undefined;
    }
    const config = known.get(key) ?? calculated(file);
    known.set(key, config);
    return config;
  };
}
