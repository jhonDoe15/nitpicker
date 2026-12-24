import { randomUUID } from 'node:crypto';
import path from 'node:path';
import { RUN_FILE_PREFIX } from '../../../../../../../shared/project-files/folders/entry-digests.mts';
import { insideFolder } from '../../../../../../../shared/paths/contained-path.mts';
import { valueOr } from '../../../../../../../shared/values/attempt/attempt.mts';
import { fieldsOf, listOf, parseJson } from '../../../../../../../shared/values/readers.mts';
import { readJsonc, referencedConfigFile } from '../../../../../preset/modules/tsconfig-files.mts';
import { acceptedByOlderCompilers } from '../../../../typecheck/removed-options/inherited-config.mts';

type Fields = Readonly<Record<string, unknown>>;

type WriteCopy = (file: string, text: string) => void;

export type RewrittenConfig = (text: string, configPath: string) => string;

export function olderReferences(writeCopy: WriteCopy): RewrittenConfig {
  const used = new Map<string, string>();

  function usedFile(file: string): string {
    const known = used.get(file);
    if (known !== undefined) {
      return known;
    }
    used.set(file, file);
    const config = fieldsOf(readJsonc(file));
    const accepted = acceptedByOlderCompilers(withUsedReferences(config, file), file);
    if (accepted === config) {
      return file;
    }
    const copy = insideFolder(
      path.dirname(file),
      `${RUN_FILE_PREFIX}reference-${randomUUID()}.json`,
      'config copy',
    );
    writeCopy(copy, `${JSON.stringify(accepted, null, 2)}\n`);
    used.set(file, copy);
    return copy;
  }

  function withUsedReferences(config: Fields, configPath: string): Fields {
    const directory = path.dirname(configPath);
    const references = listOf(config['references']);
    const rewritten = references.map((reference) => {
      const file = referencedConfigFile(directory, reference);
      const target = usedFile(file);
      return target === file
        ? reference
        : { ...fieldsOf(reference), path: relativePath(directory, target) };
    });
    return rewritten.every((reference, index) => reference === references[index])
      ? config
      : { ...config, references: rewritten };
  }

  return (text, configPath) => {
    const config = fieldsOf(valueOr(() => parseJson(text), undefined));
    const rewritten = withUsedReferences(config, configPath);
    return rewritten === config ? text : `${JSON.stringify(rewritten, null, 2)}\n`;
  };
}

function relativePath(directory: string, file: string): string {
  const relative = path.relative(directory, file).split(path.sep).join('/');
  return relative.startsWith('../') ? relative : `./${relative}`;
}
