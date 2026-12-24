import { existsSync, readFileSync } from 'node:fs';
import { pathInside } from '../../../../../shared/filesystem.mts';
import { projectFilePaths as untypedProjectFilePaths } from '../../../../../shared/project-files/project-files.mts';
import { readFileHead } from '../../../../../shared/conventions/generated/generator-marker.mts';
import { codeExtensionNames } from '../../layout.mts';
import { PACKAGE_MANIFEST_PATH } from '../../../../../shared/patterns/file-patterns.mts';

const projectFilePaths: (root: string) => string[] = untypedProjectFilePaths;

const CODE_FILE = new RegExp(`\\.(?:${codeExtensionNames.join('|')})$`, 'u');
const PLAYWRIGHT_PACKAGE = '"@playwright/test"';
const PLAYWRIGHT_IMPORT = /(?:\bfrom\s*|\brequire\(\s*|\bimport\(\s*)['"]@playwright\/test['"]/u;

/** Whether source text imports Playwright's test runner, whose fixtures take `({}, use)` parameters. */
export function importsPlaywright(text: string): boolean {
  return PLAYWRIGHT_IMPORT.test(text);
}

function isPlaywrightFile(projectRoot: string, file: string): boolean {
  const absolute = pathInside(projectRoot, file);
  return (
    CODE_FILE.test(file) &&
    absolute !== undefined &&
    existsSync(absolute) &&
    importsPlaywright(readFileHead(absolute))
  );
}

function listsPlaywright(projectRoot: string, file: string): boolean {
  const absolute = pathInside(projectRoot, file);
  return (
    PACKAGE_MANIFEST_PATH.test(file) &&
    absolute !== undefined &&
    existsSync(absolute) &&
    readFileSync(absolute, 'utf8').includes(PLAYWRIGHT_PACKAGE)
  );
}

/** The project files, relative to its root, that import Playwright's test runner near their top; none unless a
 * `package.json` of the project lists the runner. */
export function playwrightFiles(projectRoot: string): string[] {
  const files = projectFilePaths(projectRoot);
  if (!files.some((file) => listsPlaywright(projectRoot, file))) {
    return [];
  }
  return files.filter((file) => isPlaywrightFile(projectRoot, file));
}
