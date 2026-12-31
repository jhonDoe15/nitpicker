import { lstatSync } from 'node:fs';
import path from 'node:path';
import { relativePath } from '../../../../shared/paths/contained-path.mts';
import { matchesPathGlob } from '../../../../shared/paths/path-glob/path-glob.mts';
import { projectFilesUnderEach } from '../../../../shared/project-files/project-files.mts';
import { codeExtensionNames } from '../layout.mts';
import { isPackageReportFolder } from '../layout/code-files/report-folders.mts';
import type { ProgramLayout } from './workspace/workspace-types.mts';

type WalkedLayout = Pick<ProgramLayout, 'excludedGlobs'>;

const CODE_FILE = new RegExp(`\\.(?:${codeExtensionNames.join('|')})$`, 'u');

function isCodeFile(file: string): boolean {
  return CODE_FILE.test(file) && !file.endsWith('.d.ts');
}

function isSkippedDirectory(
  absolute: string,
  entry: { readonly name: string },
  { layout, projectRoot }: { layout: WalkedLayout; projectRoot: string },
): boolean {
  const relative = relativePath(projectRoot, absolute).split(path.sep).join('/');
  return (
    entry.name.startsWith('.') ||
    entry.name === 'node_modules' ||
    layout.excludedGlobs.some((glob) => matchesPathGlob(`${relative}/x`, glob)) ||
    isPackageReportFolder(absolute)
  );
}

export function codeFilesUnder(
  directories: readonly string[],
  layout: WalkedLayout,
  projectRoot: string,
): string[] {
  const walked = { layout, projectRoot };
  return projectFilesUnderEach(directories, {
    includeIgnored: true,
    skipDirectory: (absolute, entry) => isSkippedDirectory(absolute, entry, walked),
  }).filter((file) => isCodeFile(file));
}

function isInside(root: string, target: string): boolean {
  const relative = path.relative(root, target);
  return relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative);
}

export function walkRules({ projectRoot, layout }: { projectRoot: string; layout: WalkedLayout }): {
  isDirectory: (directory: string) => boolean;
  isFile: (file: string) => boolean;
} {
  const root = path.resolve(projectRoot);
  const walked = { layout, projectRoot: root };
  const plain = new Map<string, boolean>();
  function isPlainDirectory(directory: string): boolean {
    if (!plain.has(directory)) {
      const entry = lstatSync(directory, { throwIfNoEntry: false });
      const skipped = isSkippedDirectory(directory, { name: path.basename(directory) }, walked);
      plain.set(directory, entry?.isDirectory() === true && !skipped);
    }
    return plain.get(directory) === true;
  }
  function isWalkedDirectory(directory: string): boolean {
    const segments = path.relative(root, directory).split(path.sep).filter(Boolean);
    return (
      isInside(root, directory) &&
      segments
        .map((_, index) => path.join(root, ...segments.slice(0, index + 1)))
        .every((ancestor) => isPlainDirectory(ancestor))
    );
  }
  return {
    isDirectory: (directory) => isWalkedDirectory(path.resolve(directory)),
    isFile: (file) =>
      isCodeFile(file) &&
      lstatSync(file, { throwIfNoEntry: false })?.isFile() === true &&
      isWalkedDirectory(path.dirname(path.resolve(file))),
  };
}
