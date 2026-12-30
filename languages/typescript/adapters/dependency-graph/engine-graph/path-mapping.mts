import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';

type CruiseOptions = Record<string, unknown>;

const cruiserRequire = createRequire(fileURLToPath(import.meta.resolve('dependency-cruiser')));
const pluginRequire = createRequire(cruiserRequire.resolve('tsconfig-paths-webpack-plugin'));
const tsconfigPaths: unknown = pluginRequire('tsconfig-paths');
const mappingEntries: unknown = pluginRequire('tsconfig-paths/lib/mapping-entry');

type Call = (...parameters: unknown[]) => unknown;

function callable(value: unknown): value is Call {
  return typeof value === 'function';
}

function call(module: unknown, name: string, ...parameters: unknown[]): unknown {
  const member = fieldOf(module, name);
  if (!callable(member)) {
    throw new TypeError(`tsconfig-paths has no ${name} function`);
  }
  return member(...parameters);
}

function configFileOf(options: CruiseOptions): string | undefined {
  const own = fieldOf(options['tsConfig'], 'fileName');
  const fromRules = fieldOf(
    fieldOf(fieldOf(options['ruleSet'], 'options'), 'tsConfig'),
    'fileName',
  );
  const fileName = own ?? fromRules;
  return typeof fileName === 'string' ? fileName : undefined;
}

/**
 * The mapping tsconfig-paths-webpack-plugin builds for dependency-cruiser's tsconfig: its `paths`, made absolute
 * against the base the plugin uses, plus the match-all entry tsconfig-paths adds. `undefined` when the tsconfig does
 * not load there.
 */
export function pathMapping(options: CruiseOptions): readonly unknown[] | undefined {
  const configFile = configFileOf(options);
  if (configFile === undefined) {
    return [];
  }
  const loaded = call(tsconfigPaths, 'loadConfig', configFile);
  if (fieldOf(loaded, 'resultType') !== 'success') {
    return undefined;
  }
  const declaredBase = fieldOf(loaded, 'baseUrl');
  const loadedBase = fieldOf(loaded, 'absoluteBaseUrl');
  const baseUrl =
    typeof declaredBase === 'string' && declaredBase.length > 0 && typeof loadedBase === 'string'
      ? loadedBase
      : path.resolve('./');
  return listOf(
    call(mappingEntries, 'getAbsoluteMappingEntries', baseUrl, fieldOf(loaded, 'paths'), true),
  );
}
