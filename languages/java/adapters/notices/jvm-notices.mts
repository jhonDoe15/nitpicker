import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import type { ChangeNotices } from '../../../../core/languages/language-entry.mts';
import { CONFIG_FILE_NAME } from '../../../../shared/config.mts';
import type { NitpickerConfig } from '../../../../shared/values/config-types.mts';
import { fieldOf, parseJson, withoutByteOrderMark } from '../../../../shared/values/readers.mts';
import { kotlinRuleAliasNotices } from '../../catalog/kotlin/kotlin-settings.mts';
import { declaredSourceRoots } from './declared-roots.mts';
import { jvmOutsideRootsNotices } from './outside-roots-notice.mts';

type Notices<Options> = (changedFiles: readonly string[], options: Options) => readonly string[];

const outsideRoots: Notices<object> = jvmOutsideRootsNotices;
const renamedRuleNotices: (config: unknown) => readonly string[] = kotlinRuleAliasNotices;

function rawConfig(projectRoot: string): unknown {
  const file = path.join(projectRoot, CONFIG_FILE_NAME);
  return existsSync(file) ? parseJson(withoutByteOrderMark(readFileSync(file, 'utf8'))) : {};
}

export function jvmNotices(
  config: NitpickerConfig,
  headPolicy: unknown,
  projectRoot: string,
): ChangeNotices {
  const renamed = renamedRuleNotices(rawConfig(projectRoot));
  return (changedFiles) => [
    ...renamed,
    ...outsideRoots(changedFiles, {
      preset: config.preset,
      exclude: fieldOf(headPolicy, 'exclude'),
      declaredRoots: declaredSourceRoots(projectRoot),
    }),
  ];
}
