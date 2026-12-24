import { fieldsOf } from '../json/fields.mts';

const OPTIONS = ['gradle', 'maven', 'build'];

export function sourcesOf(value: unknown): Record<string, string> {
  return Object.fromEntries(
    Object.entries(fieldsOf(value) ?? {}).flatMap(([file, text]) =>
      typeof text === 'string' ? [[file, text]] : [],
    ),
  );
}

export function runOptions(argv: readonly string[]): Record<string, string> {
  return Object.fromEntries(
    OPTIONS.flatMap((name) => {
      const prefix = `--${name}=`;
      const given = argv.find((argument) => argument.startsWith(prefix));
      return given === undefined ? [] : [[name, given.slice(prefix.length)]];
    }),
  );
}

export function driftReport({
  added,
  removed,
  closedGaps,
}: {
  readonly added: readonly string[];
  readonly removed: readonly string[];
  readonly closedGaps: readonly string[];
}): string {
  return [
    'Stale overlap probe fixture (run npm run gen:overlap-probe):',
    ...removed.map((line) => `- ${line}`),
    ...added.map((line) => `+ ${line}`),
    ...closedGaps.map((line) => `engine reports it now, remove it from ENGINE_GAPS: ${line}`),
  ].join('\n');
}
