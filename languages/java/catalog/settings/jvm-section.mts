import { GRADLE_PRESETS } from '../gradle-presets.mts';
import { configError } from '../../../../shared/config.mts';
import { suggestionOrAllowed } from '../../../../shared/messages/closest-match.mts';
import { isPlainObject, textOf, type Fields } from '../../../../shared/values/readers.mts';

export function validateJvmSection(
  config: Fields,
  key: string,
  allowedKeys: readonly string[],
): Fields | undefined {
  const section = config[key];
  if (section === undefined) {
    return undefined;
  }
  if (!GRADLE_PRESETS.includes(textOf(config['preset']))) {
    throw configError(
      `"${key}" is only supported with ${GRADLE_PRESETS.map((preset) => `"preset": "${preset}"`).join(' or ')}`,
    );
  }
  if (!isPlainObject(section)) {
    throw configError(`"${key}" must be an object`);
  }
  for (const name of Object.keys(section)) {
    if (!allowedKeys.includes(name)) {
      throw configError(`unknown key "${key}.${name}"${suggestionOrAllowed(name, allowedKeys)}`);
    }
  }
  return section;
}
