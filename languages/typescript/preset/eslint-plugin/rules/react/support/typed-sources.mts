import type TypeScript from 'typescript';
import { scriptKindOf } from '../../../../modules/module-sources.mts';
import { ts } from '../../typed/typescript-views.mts';
import { readTextFile } from './file-reads.mts';

export type { StampedCache } from '../../../../modules/stamped-file-cache.mts';

export function parsedSource(file: string, text: string): TypeScript.SourceFile {
  return ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, scriptKindOf(file));
}

export function parsedFile(file: string): TypeScript.SourceFile | undefined {
  const read = readTextFile(file);
  return read.kind === 'read' ? parsedSource(file, read.text) : undefined;
}
