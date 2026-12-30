import path from 'node:path';
import {
  engineStepOutput,
  isListable,
  type Environment,
} from '../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../shared/engine/engine-rows.mts';
import { isUnanswered } from '../../../../shared/engine/notices/notice-scope.mts';
import { fieldOf, parseJson, textOf } from '../../../../shared/values/readers.mts';

const RENAMED_STEP = {
  step: 'typescript-renamed',
  tool: 'duplicates',
  label: 'the search for renamed copies',
  unchecked: 'The check for copies with other names',
};

export type Unparsed = { readonly file: string; readonly reason: string };

function handedBack(line: unknown): Unparsed[] {
  const entry = fieldOf(line, 'handBack');
  return entry === undefined
    ? []
    : [{ file: textOf(fieldOf(entry, 'file')), reason: textOf(fieldOf(entry, 'detail')) }];
}

export function writeBlanked(
  files: readonly string[],
  {
    projectRoot,
    tree,
    dropsRows,
    copies,
    environment,
  }: {
    readonly projectRoot: string;
    readonly tree: string;
    readonly dropsRows: boolean;
    readonly copies?: number | undefined;
    readonly environment: Environment;
  },
): readonly Unparsed[] | undefined {
  const listed = files
    .map((file) => ({ path: path.join(projectRoot, file), display: file }))
    .filter((file) => isListable(file));
  const flags = [
    ...['--tree', tree],
    ...(dropsRows ? ['--drop-rows'] : []),
    ...(copies === undefined ? [] : ['--copies', String(copies)]),
  ];
  const unparsed = engineStepOutput(
    'typescript-renamed',
    { files: listed, environment, flags, step: RENAMED_STEP },
    (out) => [...readEngineLinesSync(out, parseJson)].flatMap(handedBack),
  );
  return isUnanswered(unparsed) ? undefined : (unparsed ?? []);
}
