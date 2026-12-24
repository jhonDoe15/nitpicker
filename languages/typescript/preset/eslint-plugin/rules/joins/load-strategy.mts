import { readFileSync } from 'node:fs';
import path from 'node:path';
import { firstFileIn as untypedFirstFileIn } from '../../../../../../shared/filesystem.mts';
import { behaviourBesideDeclaration } from '../../../dependency-versions/library-behaviour.mts';
import { nearestManifest } from '../dependencies/package-manifest.mts';

export type LoadStrategy = 'joined' | 'not-joined' | 'version-default';

const firstFileIn: (root: string, names: readonly string[]) => string | undefined =
  untypedFirstFileIn;

const CONFIGS = ['', 'src/'].flatMap((folder) =>
  ['ts', 'js', 'mjs', 'cjs'].map((extension) => `${folder}mikro-orm.config.${extension}`),
);
const TEXT_OR_COMMENT =
  /(?<text>'(?:[^'\\\n]|\\.)*'|"(?:[^"\\\n]|\\.)*"|`(?:[^`\\]|\\[\s\S])*`)|\/\*[\s\S]*?\*\/|\/\/.*$/gmu;
const SETTING = /\bloadStrategy\b['"]?\s*(?:[:=]\s*(?<value>[^,;}\n]*))?/gu;
const JOINED = /^(?:(?<quote>['"`])joined\k<quote>|\w+\.JOINED)(?:\s+as\s+const)?\s*$/u;

function configText(directory: string, name: string): string {
  const file = firstFileIn(directory, [name]);
  return file === undefined
    ? ''
    : readFileSync(file, 'utf8').replaceAll(TEXT_OR_COMMENT, (_match, text?: string) => text ?? '');
}

export function configuredStrategy(fileDirectory: string): LoadStrategy {
  const manifest = nearestManifest(fileDirectory);
  if (manifest?.kind !== 'manifest') {
    return 'version-default';
  }
  const directory = path.dirname(manifest.file);
  const settings = CONFIGS.flatMap((name) => [...configText(directory, name).matchAll(SETTING)]);
  if (settings.length === 0) {
    return 'version-default';
  }
  return settings.every(({ groups }) => JOINED.test(groups?.['value'] ?? ''))
    ? 'joined'
    : 'not-joined';
}

export function findJoinsByDefault(fileDirectory: string, declaringFile: string): boolean {
  const strategy = configuredStrategy(fileDirectory);
  return strategy === 'version-default'
    ? behaviourBesideDeclaration('mikro-orm/find-joins-collections', declaringFile) === 'holds'
    : strategy === 'joined';
}
