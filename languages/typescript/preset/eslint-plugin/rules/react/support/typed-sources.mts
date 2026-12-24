import type TypeScript from 'typescript';
import {
  isExported as untypedIsExported,
  scriptKindOf as untypedScriptKindOf,
} from '../../../../modules/module-sources.mts';
import { readStamped as untypedReadStamped } from '../../../../modules/stamped-file-cache.mts';
import type { StampedCache } from '../../../../modules/stamped-file-cache.mts';
import { ts } from '../../typed/typescript-views.mts';
import { readTextFile } from './file-reads.mts';

export type { StampedCache } from '../../../../modules/stamped-file-cache.mts';

export const isExported: (statement: TypeScript.Node) => boolean = untypedIsExported;
export const scriptKindOf: (file: string) => TypeScript.ScriptKind = untypedScriptKindOf;
export const readStamped: <Value>(
  cache: StampedCache<Value>,
  file: string,
  read: (file: string) => Value,
) => Value | undefined = untypedReadStamped;

export function parsedSource(file: string, text: string): TypeScript.SourceFile {
  return ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, scriptKindOf(file));
}

export function parsedFile(file: string): TypeScript.SourceFile | undefined {
  const read = readTextFile(file);
  return read.kind === 'read' ? parsedSource(file, read.text) : undefined;
}
