import { readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fieldsOf } from '../../../../../shared/values/readers.mts';
import {
  drivesApi,
  errorCode,
  hasJavaScriptApi,
  supportsRedirect,
} from '../../../typescript-api/api-redirect.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';

const EVERY_DEPRECATION = '6.0';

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

export async function acceptDeprecatedOptions(tsconfigPath: string): Promise<void> {
  const parsed = typescriptApi().parseConfigFileTextToJson(
    tsconfigPath,
    await readFile(tsconfigPath, 'utf8'),
  );
  const config = fieldsOf(parsed.config);
  const compilerOptions = {
    ...fieldsOf(config['compilerOptions']),
    ignoreDeprecations: EVERY_DEPRECATION,
  };
  await writeFile(tsconfigPath, `${JSON.stringify({ ...config, compilerOptions }, null, 2)}\n`);
}
