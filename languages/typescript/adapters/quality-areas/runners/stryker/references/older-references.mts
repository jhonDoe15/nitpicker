import { randomUUID } from 'node:crypto';
import path from 'node:path';
import { RUN_FILE_PREFIX } from '../../../../../../../shared/project-files/folders/entry-digests.mts';
import { insideFolder } from '../../../../../../../shared/paths/contained-path.mts';
import { valueOr } from '../../../../../../../shared/values/attempt/attempt.mts';
import { fieldsOf, listOf, parseJson } from '../../../../../../../shared/values/readers.mts';
import { readJsonc, referencedConfigFile } from '../../../../../preset/modules/tsconfig-files.mts';
import { acceptedByOlderCompilers } from '../../../../typecheck/removed-options/inherited-config.mts';

type Fields = Readonly<Record<string, unknown>>;

type Project = {
  readonly file: string;
  readonly accepted: Fields;
  readonly isRefused: boolean;
  readonly references: readonly string[];
};

type WriteCopy = (file: string, text: string) => void;

export type RewrittenConfig = (text: string, configPath: string) => string;

function referencedFiles(config: Fields, configPath: string): string[] {
  return listOf(config['references']).map((reference) =>
    referencedConfigFile(path.dirname(configPath), reference),
  );
}

function referencedProjects(config: Fields, configPath: string): Project[] {
  const files = new Set(referencedFiles(config, configPath));
  const projects: Project[] = [];
  for (const file of files) {
    const own = fieldsOf(readJsonc(file));
    const accepted = acceptedByOlderCompilers(own, file);
    const references = referencedFiles(own, file);
    projects.push({ file, accepted, isRefused: accepted !== own, references });
    for (const reference of references) {
      files.add(reference);
    }
  }
  return projects;
}

function projectsToCopy(projects: readonly Project[]): Project[] {
  const copied = new Set(projects.filter(({ isRefused }) => isRefused).map(({ file }) => file));
  for (const file of copied) {
    for (const project of projects) {
      if (project.references.includes(file)) {
        copied.add(project.file);
      }
    }
  }
  return projects.filter(({ file }) => copied.has(file));
}

function copyPath(file: string): string {
  const name = `${RUN_FILE_PREFIX}reference-${randomUUID()}.json`;
  return insideFolder(path.dirname(file), name, 'config copy');
}

function relativePath(directory: string, file: string): string {
  const relative = path.relative(directory, file).split(path.sep).join('/');
  return relative.startsWith('../') ? relative : `./${relative}`;
}

function withCopies(
  config: Fields,
  configPath: string,
  copies: ReadonlyMap<string, string>,
): Fields {
  const directory = path.dirname(configPath);
  if (!referencedFiles(config, configPath).some((file) => copies.has(file))) {
    return config;
  }
  const references = listOf(config['references']).map((reference) => {
    const copy = copies.get(referencedConfigFile(directory, reference));
    return copy === undefined
      ? reference
      : { ...fieldsOf(reference), path: relativePath(directory, copy) };
  });
  return { ...config, references };
}

export function olderReferences(writeCopy: WriteCopy): RewrittenConfig {
  const copies = new Map<string, string>();
  return (text, configPath) => {
    const config = fieldsOf(valueOr(() => parseJson(text), undefined));
    const added = projectsToCopy(referencedProjects(config, configPath))
      .filter(({ file }) => !copies.has(file))
      .map((project) => ({ ...project, copy: copyPath(project.file) }));
    for (const { file, copy } of added) {
      copies.set(file, copy);
    }
    for (const { file, accepted, copy } of added) {
      writeCopy(copy, `${JSON.stringify(withCopies(accepted, file, copies), null, 2)}\n`);
    }
    const rewritten = withCopies(config, configPath, copies);
    return rewritten === config ? text : `${JSON.stringify(rewritten, null, 2)}\n`;
  };
}
