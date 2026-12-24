import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { containedPath } from '../../../core/fix/tool-steps/paths/contained-path.mts';

export const KOTLIN_BUILD = 'build.gradle.kts';
const KOTLIN_PLUGIN = /(?<=kotlin\("jvm"\) version ")[^"]+/u;
export const SWALLOWED_KOTLIN = `package demo

class Parser {
    fun parse(text: String): Int {
        try {
            return text.toInt()
        } catch (e: NumberFormatException) {
        }
        return 0
    }

    fun names(value: Any): List<String> = value as List<String>
}
`;

export function useKotlin(root: string, version: string): void {
  const file = containedPath(root, KOTLIN_BUILD);
  const build = existsSync(file) ? readFileSync(file, 'utf8') : '';
  if (!KOTLIN_PLUGIN.test(build)) {
    throw new Error('Only the kotlin sample takes a Kotlin version');
  }
  writeFileSync(
    file,
    build.replace(KOTLIN_PLUGIN, () => version),
  );
}
