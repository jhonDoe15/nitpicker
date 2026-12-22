import { spawnSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import path from 'node:path';
import { hashConfigurationFiles } from '../../../../shared/input-sets/configuration-hash.mts';
import { importClosure } from '../../../../shared/import-closure.mts';
import { checkoutModulePath } from '../../../../shared/paths/checkout-module.mts';
import { PROBE_TIMEOUT_MS } from '../../../../shared/processes/deadlines.mts';

const PACKAGE_ROOT = path.resolve(import.meta.dirname, '../../../..');
const TEST_ONLY_FOLDERS = ['fixtures', 'test-support'];
const TEST_FILE = /\.test\.m[jt]s$/u;

type LanguageFiles = {
  readonly language: string;
  readonly runnerPath: string;
  readonly testFile?: RegExp;
  readonly skippedFolders?: readonly string[];
};

function resourceFiles({
  language,
  testFile = TEST_FILE,
  skippedFolders = [],
}: LanguageFiles): string[] {
  const languages = path.join(PACKAGE_ROOT, 'languages');
  const root = path.resolve(languages, language);
  if (!root.startsWith(languages + path.sep)) {
    throw new Error(`${language} is not a language folder`);
  }
  const skipped = new Set([...TEST_ONLY_FOLDERS, ...skippedFolders]);
  return readdirSync(root, { recursive: true, encoding: 'utf8' })
    .filter((file) => path.extname(file) !== '' && !testFile.test(file))
    .filter((file) => !file.split(path.sep).some((folder) => skipped.has(folder)))
    .map((file) => path.relative(PACKAGE_ROOT, path.join(root, file)));
}

export function configurationFiles(files: LanguageFiles): string[] {
  const entry = path.relative(PACKAGE_ROOT, files.runnerPath);
  const imported: readonly string[] = [...importClosure([entry], PACKAGE_ROOT).keys()];
  return [...new Set([...resourceFiles(files), ...imported])].toSorted();
}

export function configurationHash(files: LanguageFiles, settings: unknown): string {
  return hashConfigurationFiles(PACKAGE_ROOT, settings, configurationFiles(files));
}

export function probeVersion(
  command: string,
  args: readonly string[],
  cwd: string,
): string | undefined {
  const result = spawnSync(command, args, { cwd, encoding: 'utf8', timeout: PROBE_TIMEOUT_MS });
  return result.status === 0 ? result.stdout.trim() : undefined;
}

export const PACKAGE_CLI: string = checkoutModulePath(path.join(PACKAGE_ROOT, 'core/cli.mjs'));
