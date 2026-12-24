import { readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fieldOf, fieldsOf, parseJson } from '../../../../../shared/values/readers.mts';
import {
  drivesApi,
  errorCode,
  hasJavaScriptApi,
  supportsRedirect,
} from '../../../typescript-api/api-redirect.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';

const EVERY_DEPRECATION = '6.0';
const UNSET_IN_EXTENDING_CONFIG = fieldOf(parseJson('{"value":null}'), 'value');
const REMOVED_IN_5_5 = [
  'charset',
  'importsNotUsedAsValues',
  'keyofStringsOnly',
  'noImplicitUseStrict',
  'noStrictGenericChecks',
  'out',
  'preserveValueImports',
  'suppressExcessPropertyErrors',
  'suppressImplicitAnyIndexErrors',
];
const DEFAULTS_BEFORE_6: Readonly<Record<string, unknown>> = {
  noUncheckedSideEffectImports: false,
  strict: false,
  types: ['*'],
};

function projectTypeScript(projectRoot: string): string | undefined {
  try {
    return createRequire(path.join(projectRoot, 'package.json')).resolve('typescript');
  } catch (error) {
    if (errorCode(error) === 'MODULE_NOT_FOUND') {
      return undefined;
    }
    throw error;
  }
}

export function checksWithNewerTypeScript(
  projectRoot: string,
  redirects: boolean = supportsRedirect(),
): boolean {
  const installed = projectTypeScript(projectRoot);
  return (
    redirects && installed !== undefined && hasJavaScriptApi(installed) && !drivesApi(installed)
  );
}

function olderOptions(tsconfigPath: string, config: object): Readonly<Record<string, unknown>> {
  const ts = typescriptApi();
  const host = { ...ts.sys, readDirectory: (): string[] => [] };
  const { options } = ts.parseJsonConfigFileContent(
    structuredClone(config),
    host,
    path.dirname(tsconfigPath),
  );
  const unset = REMOVED_IN_5_5.filter((name) => options[name] !== undefined);
  const defaulted = Object.entries(DEFAULTS_BEFORE_6).filter(
    ([name]) => options[name] === undefined,
  );
  return {
    ...Object.fromEntries(unset.map((name) => [name, UNSET_IN_EXTENDING_CONFIG])),
    ...Object.fromEntries(defaulted),
    ignoreDeprecations: EVERY_DEPRECATION,
  };
}

export async function acceptOlderOptions(tsconfigPath: string): Promise<void> {
  const parsed = typescriptApi().parseConfigFileTextToJson(
    tsconfigPath,
    await readFile(tsconfigPath, 'utf8'),
  );
  const config = fieldsOf(parsed.config);
  const compilerOptions = {
    ...fieldsOf(config['compilerOptions']),
    ...olderOptions(tsconfigPath, config),
  };
  await writeFile(tsconfigPath, `${JSON.stringify({ ...config, compilerOptions }, null, 2)}\n`);
}
