import { existsSync, readFileSync } from 'node:fs';
import { pathInside } from '../../../../../shared/filesystem.mts';
import { projectFilePaths } from '../../../../../shared/project-files/project-files.mts';
import { readFileHead } from '../../../../../shared/conventions/generated/generator-marker.mts';
import type { MayHold } from '../../../../../shared/engine/words/files-with-words.mts';
import { codeExtensionNames } from '../../layout.mts';
import { PACKAGE_MANIFEST_PATH } from '../../../../../shared/patterns/file-patterns.mts';

const CODE_FILE = new RegExp(`\\.(?:${codeExtensionNames.join('|')})$`, 'u');
const PLAYWRIGHT_PACKAGE = '"@playwright/test"';
export const PLAYWRIGHT_WORDS = { words: ['@playwright/test'], anyCase: false };
const PLAYWRIGHT_IMPORT = /(?:\bfrom\s*|\brequire\(\s*|\bimport\(\s*)['"]@playwright\/test['"]/u;

/** Whether source text imports Playwright's test runner, whose fixtures take `({}, use)` parameters. */
export function importsPlaywright(text: string): boolean {
  return PLAYWRIGHT_IMPORT.test(text);
}

function isPlaywrightFile(projectRoot: string, file: string): boolean {
  const absolute = CODE_FILE.test(file) ? pathInside(projectRoot, file) : undefined;
  return (
    absolute !== undefined && existsSync(absolute) && importsPlaywright(readFileHead(absolute))
  );
}

function listsPlaywright(projectRoot: string, file: string): boolean {
  const absolute = PACKAGE_MANIFEST_PATH.test(file) ? pathInside(projectRoot, file) : undefined;
  return (
    absolute !== undefined &&
    existsSync(absolute) &&
    readFileSync(absolute, 'utf8').includes(PLAYWRIGHT_PACKAGE)
  );
}

/** The project files, relative to its root, that import Playwright's test runner near their top; none unless a
 * `package.json` of the project lists the runner. */
export function playwrightFiles(projectRoot: string, mayImport: MayHold = () => true): string[] {
  const files = projectFilePaths(projectRoot);
  if (!files.some((file) => listsPlaywright(projectRoot, file))) {
    return [];
  }
  return files.filter((file) => mayImport(file) && isPlaywrightFile(projectRoot, file));
}
