import { readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { runGit } from '../../git/repository/command.mts';
import { valueOr } from '../../../../shared/values/attempt/attempt.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';

type OutsideTreeRequest = {
  readonly currentProjectRoot: string;
  readonly repositoryRoot: string;
  readonly relativeProjectPath: string;
  readonly headPolicy: unknown;
};

const INSTALL_MARKERS = ['.package-lock.json', '.modules.yaml', '.yarn-state.yml'];

function entriesOf(folder: string): string[] {
  return valueOr(() => readdirSync(folder).toSorted(), []);
}

function stampOf(file: string): string {
  const found = statSync(file, { throwIfNoEntry: false });
  return found === undefined ? '' : `${file}:${String(found.mtimeMs)}:${String(found.size)}`;
}

function nodePackages(modules: string): string[] {
  return entriesOf(modules)
    .filter((name) => !name.startsWith('.'))
    .flatMap((name) =>
      name.startsWith('@')
        ? entriesOf(path.join(modules, name)).map((scoped) => path.join(name, scoped))
        : [name],
    );
}

function pythonPackageFolders(folder: string): string[] {
  const libraries = path.join(folder, '.venv', 'lib');
  return entriesOf(libraries).map((version) => path.join(libraries, version, 'site-packages'));
}

function installedIn(folder: string): string[] {
  const modules = path.join(folder, 'node_modules');
  return [
    ...INSTALL_MARKERS.map((marker) => path.join(modules, marker)),
    ...nodePackages(modules).map((name) => path.join(modules, name, 'package.json')),
    ...pythonPackageFolders(folder),
  ].map(stampOf);
}

function projectFolders({ currentProjectRoot, relativeProjectPath }: OutsideTreeRequest): string[] {
  const depth = relativeProjectPath.split(path.sep).filter((part) => part !== '' && part !== '.');
  return Array.from({ length: depth.length + 1 }, (_, up) =>
    path.resolve(currentProjectRoot, ...Array.from({ length: up }, () => '..')),
  );
}

function historyHead({ repositoryRoot, headPolicy }: OutsideTreeRequest): string | undefined {
  return fieldOf(fieldOf(headPolicy, 'history'), 'coChange') === true
    ? runGit(repositoryRoot, ['rev-parse', 'HEAD']).trim()
    : undefined;
}

export function outsideTreeState(request: OutsideTreeRequest): {
  readonly installed: readonly string[];
  readonly historyHead: string | undefined;
} {
  return {
    installed: projectFolders(request).flatMap(installedIn).filter(Boolean),
    historyHead: historyHead(request),
  };
}
