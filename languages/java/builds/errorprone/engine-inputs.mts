import { writeFileSync } from 'node:fs';
import {
  androidCompatible,
  encodingOf,
  levelArguments,
  lombokVersions,
  lookupEntries,
  modulePathEntries,
} from './engine-arguments.mts';
import { testOnly } from './engine-checks.mts';
import { contextFiles } from './processors/processor-sources.mts';

const ERROR_PRONE_RULES = '_ErrorProne';

/** The files the engine reads for one arguments file: its sources, class path and module path. */
export type Inputs = {
  readonly listed: string;
  readonly lookup: string;
  readonly modules: string;
  readonly modulePath: readonly string[];
};

export function writeInputs(
  file: string,
  head: readonly string[],
  sources: readonly string[],
): Inputs {
  const listed = `${file}.engine-sources.txt`;
  const lookup = `${file}.engine-classpath.txt`;
  const modules = `${file}.engine-modulepath.txt`;
  const read = [...sources, ...contextFiles(head, sources)];
  writeFileSync(listed, read.map((source) => `${source}\n`).join(''));
  writeFileSync(lookup, lookupEntries(head).join('\n'));
  const modulePath = modulePathEntries(head);
  writeFileSync(modules, modulePath.join('\n'));
  return { listed, lookup, modules, modulePath };
}

function lombokVersionArguments(head: readonly string[]): string[] {
  const [version] = lombokVersions(head);
  return version === undefined ? [] : ['--lombok-version', version];
}

export function engineArguments(
  { head, lombok }: { readonly head: readonly string[]; readonly lombok: boolean },
  { listed, lookup, modules, modulePath, classes }: Inputs & { readonly classes: string },
  report: string,
): string[] {
  const encoding = encodingOf(head);
  return [
    ...['--files', listed, '--rules', ERROR_PRONE_RULES, '--classpath', lookup],
    ...(modulePath.length === 0 ? [] : ['--module-path', modules]),
    ...levelArguments(head),
    ...(lombok ? ['--lombok', '--classes', classes, ...lombokVersionArguments(head)] : []),
    ...(testOnly(head) ? ['--test-only'] : []),
    ...(androidCompatible(head) ? ['--android-compatible'] : []),
    ...(encoding === undefined ? [] : ['--encoding', encoding]),
    ...['--out', report],
  ];
}
