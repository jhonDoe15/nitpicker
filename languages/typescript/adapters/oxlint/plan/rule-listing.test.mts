import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { called, transpiled } from '../test-support/analyzer-views.mts';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import { importClosure } from '../../../../../shared/import-closure.mts';
import { environmentWithoutGit } from '../../../../../shared/test-support/environment/git-free-environment.mts';

const PACKAGE_ROOT = realpathSync(path.resolve(import.meta.dirname, '../../../../..'));
const LISTING_MODULE = 'languages/typescript/adapters/oxlint/plan/rule-listing.mjs';
const NO_RULES_CONFIG = 'languages/typescript/adapters/oxlint/plan/no-rules.json';
const COMPILER_FOLDERS = 'core/tooling/compilers/compiler-folders.json';
const HERMETIC_GIT = {
  ...environmentWithoutGit(),
  GIT_CONFIG_GLOBAL: '/dev/null',
  GIT_CONFIG_NOSYSTEM: '1',
};
const GIT_TIMEOUT_MS = 10_000;
const typescript: unknown = createRequire(import.meta.url)('typescript-js-api');

function shippedContents(file: string, contents: string) {
  const source = checkoutModulePath(path.join(PACKAGE_ROOT, file));
  return source.endsWith('.mts') ? transpiled(contents, source, typescript) : contents;
}

function installedInIgnoredFolder(clone: string) {
  execFileSync('git', ['init', '--quiet'], {
    cwd: clone,
    env: HERMETIC_GIT,
    timeout: GIT_TIMEOUT_MS,
  });
  writeFileSync(path.join(clone, '.gitignore'), 'node_modules\n');
  const installed = path.join(clone, 'node_modules/nitpicker');
  for (const [file, contents] of importClosure(
    [LISTING_MODULE, NO_RULES_CONFIG, 'package.json', COMPILER_FOLDERS],
    PACKAGE_ROOT,
  )) {
    const shipped = path.join(installed, file.replace(/\.mts$/u, '.mjs'));
    mkdirSync(path.dirname(shipped), { recursive: true });
    writeFileSync(shipped, shippedContents(file, contents));
  }
  symlinkSync(path.join(PACKAGE_ROOT, 'node_modules'), path.join(installed, 'node_modules'), 'dir');
  return installed;
}

describe('the oxlint rule listing', () => {
  let clone: string;
  let installed: string;

  beforeAll(() => {
    clone = mkdtempSync(path.join(tmpdir(), 'nitpicker-hook-clone-'));
    installed = installedInIgnoredFolder(clone);
    writeFileSync(path.join(clone, 'oxlint.config.ts'), 'export default {};\n');
  });

  afterAll(() => {
    rmSync(clone, { recursive: true, force: true });
  });

  async function listsRules(environment: Environment): Promise<boolean> {
    const listing: unknown = await import(pathToFileURL(path.join(installed, LISTING_MODULE)).href);
    const rules: unknown = await called(fieldOf(listing, 'listNativeRules'), [environment]);
    return listOf(rules).some((rule) => fieldOf(rule, 'value') === 'no-debugger');
  }

  it('lists the rules from a copy inside a folder its git clone ignores, as pre-commit installs it', async () => {
    expect(await listsRules(process.env)).toBe(true);
  });

  it.skipIf(findEngine(process.env) === undefined)(
    "lists them on the engine beside a project's TypeScript oxlint config",
    async () => {
      const engine = String(findEngine(process.env));

      expect(await listsRules({ ...process.env, NITPICKER_ENGINE: engine })).toBe(true);
    },
  );
});
