import type { Linter } from 'eslint';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import {
  FRESH_MODULES_VARIABLE,
  metadataConfigModuleUrl,
} from '../../../../../../shared/processes/run-hosts/fresh-modules.mts';
import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';
import { type ConfigData, configData } from './config-data.mts';

function isEntry(entry: unknown): entry is Linter.Config {
  return typeof entry === 'object' && entry !== null && !Array.isArray(entry);
}

/** The entries of a flat config module, evaluated again for each value of the fresh-modules variable. */
export async function evaluatedConfig(
  root: string,
  configPath: string,
  environment: Environment,
): Promise<ConfigData> {
  const loaded: unknown = await import(
    metadataConfigModuleUrl(configPath, {
      [FRESH_MODULES_VARIABLE]: environment[FRESH_MODULES_VARIABLE],
    })
  );
  return configData(root, listOf(fieldOf(loaded, 'default')).filter(isEntry));
}
