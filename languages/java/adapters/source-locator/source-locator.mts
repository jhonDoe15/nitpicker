import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { resolveInside as untypedResolveInside } from '../../../../shared/conventions/read-inside.mts';
import { underRoot } from '../../builds/paths/module-path.mts';

type Locate = (packageDirectory: string, fileName: string) => string | undefined;
type KotlinFile = { readonly path: string; readonly packageName: string };

const PACKAGE_DECLARATION = /^\s*package\s+([\w.`]+)/m;
const resolveInside: (root: string, relative: string) => string | undefined = untypedResolveInside;

export function sourceLocator(projectRoot: string, sourceRoots: readonly string[]): Locate {
  let kotlinFiles: KotlinFile[] | undefined;
  return (packageDirectory, fileName) => {
    const direct = sourceRoots
      .map((sourceRoot) => [sourceRoot, packageDirectory, fileName].filter(Boolean).join('/'))
      .find((candidate) => {
        const full = resolveInside(projectRoot, candidate);
        return full !== undefined && existsSync(full);
      });
    if (direct !== undefined || !fileName.endsWith('.kt')) {
      return direct;
    }
    kotlinFiles ??= declaredKotlinFiles(projectRoot, sourceRoots);
    const packageName = packageDirectory.replaceAll('/', '.');
    return kotlinFiles.find(
      (file) => file.packageName === packageName && file.path.endsWith(`/${fileName}`),
    )?.path;
  };
}

export function sourceFileOf(
  locate: Locate,
  className: string,
  fileName: string | undefined,
): string | undefined {
  const parts = className.split('.');
  const directory = parts.slice(0, -1).join('/');
  const simple = className.slice(className.lastIndexOf('.') + 1).replace(/\$[\s\S]*$/u, '');
  return fileName === undefined
    ? (locate(directory, `${simple}.java`) ?? locate(directory, `${simple}.kt`))
    : locate(directory, fileName);
}

function declaredKotlinFiles(projectRoot: string, sourceRoots: readonly string[]): KotlinFile[] {
  return sourceRoots.flatMap((sourceRoot) => {
    const directory = resolveInside(projectRoot, sourceRoot);
    if (directory === undefined || !existsSync(directory)) {
      return [];
    }
    return readdirSync(directory, { recursive: true, encoding: 'utf8' })
      .filter((entry) => entry.endsWith('.kt'))
      .map((entry) => {
        const relative = underRoot(sourceRoot, entry.replaceAll('\\', '/'));
        return {
          path: relative,
          packageName: declaredPackage(readFileSync(path.join(directory, entry), 'utf8')),
        };
      });
  });
}

export function declaredPackage(text: string): string {
  return PACKAGE_DECLARATION.exec(text)?.[1]?.replaceAll('`', '') ?? '';
}
