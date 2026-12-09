import { readFileSync } from 'node:fs';
import { fieldOf, parseJson } from '../../../../shared/values/readers.mts';
/** The value an engine call gives a flag, or undefined when the call does not name the flag. */
export function flagValue(
  argumentList: readonly string[] | undefined,
  flag: string,
): string | undefined {
  const list = argumentList ?? [];
  const at = list.indexOf(flag);
  return at === -1 ? undefined : list[at + 1];
}

/** The value the `--run` file of an engine call gives a setting, or undefined when it gives none. */
export function runSetting(
  argumentList: readonly string[] | undefined,
  setting: string,
): unknown {
  const file = flagValue(argumentList, '--run');
  return file === undefined ? undefined : fieldOf(parseJson(readFileSync(file, 'utf8')), setting);
}
