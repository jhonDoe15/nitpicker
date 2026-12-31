import { createHash } from 'node:crypto';
import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import path from 'node:path';
import { gradleBuildRoot } from '../../../adapters/gradle-wrapper/gradle-command.mts';
import { messageOf } from '../../../../../shared/values/readers.mts';

type Environment = Readonly<Record<string, string | undefined>>;

const SETTING =
  /^\s*(org\.gradle(?:\.unsafe)?\.configuration-cache(?:\.problems)?)\s*[=:]\s*(\S*)\s*$/gmu;
const REFUSED = /configuration[ -]cache/iu;

function settingsIn(folder: string): [string, string][] {
  const file = path.join(folder, 'gradle.properties');
  const text = existsSync(file) ? readFileSync(file, 'utf8') : '';
  return [...text.matchAll(SETTING)].map((match) => [
    String(match[1]).replace('.unsafe', ''),
    String(match[2]),
  ]);
}

/** Whether the project turns Gradle's configuration cache on itself, and lets its problems fail the build. */
export function usesConfigurationCache(projectRoot: string, environment: Environment): boolean {
  const userHome = environment['GRADLE_USER_HOME'] || path.join(homedir(), '.gradle');
  const set = new Map([...settingsIn(gradleBuildRoot(projectRoot)), ...settingsIn(userHome)]);
  return (
    set.get('org.gradle.configuration-cache') === 'true' &&
    set.get('org.gradle.configuration-cache.problems') !== 'warn'
  );
}

export function cacheFlags(cached: boolean): string[] {
  return cached ? ['--configuration-cache'] : ['--no-configuration-cache'];
}

export function refusedByCache(error: unknown): boolean {
  return REFUSED.test(messageOf(error));
}

/** A file whose path and content stay the same from run to run, as the configuration cache takes both as inputs. */
export function stableFile(text: string): string {
  const hash = createHash('sha256').update(text).digest('hex').slice(0, 16);
  const file = path.join(tmpdir(), `nitpicker-wanted-tools-${hash}.json`);
  if (!existsSync(file) || readFileSync(file, 'utf8') !== text) {
    const partial = `${file}.${String(process.pid)}`;
    writeFileSync(partial, text);
    renameSync(partial, file);
  }
  return file;
}
