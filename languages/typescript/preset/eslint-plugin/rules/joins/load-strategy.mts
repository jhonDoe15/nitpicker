import { readFileSync } from 'node:fs';
import path from 'node:path';
import { firstFileIn as untypedFirstFileIn } from '../../../../../../shared/filesystem.mts';
import { behaviourBesideDeclaration } from '../../../dependency-versions/library-behaviour.mts';
import { nearestManifest, type Manifest } from '../dependencies/package-manifest.mts';
import { decodedText } from '../../../../../../shared/source-text/encoding/marked-text.mts';

const UNKNOWN = 'unknown';
const VERSION_DEFAULT = 'version-default';
export type LoadStrategy = 'joined' | 'never-joined' | 'not-joined' | typeof VERSION_DEFAULT;
type Driver = 'mongodb' | 'sql' | 'several' | typeof UNKNOWN;

type ReadManifest = Extract<Manifest, { kind: 'manifest' }>;

const firstFileIn: (root: string, names: readonly string[]) => string | undefined =
  untypedFirstFileIn;

const MONGO_DRIVER = '@mikro-orm/mongodb';
const SQL_DRIVERS = [
  'better-sqlite',
  'knex',
  'libsql',
  'mariadb',
  'mssql',
  'mysql',
  'oracledb',
  'postgresql',
  'sql',
  'sqlite',
].map((name) => `@mikro-orm/${name}`);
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
    : decodedText(readFileSync(file)).replaceAll(
        TEXT_OR_COMMENT,
        (_match, text?: string) => text ?? '',
      );
}

function driverOf({ runtime, development }: ReadManifest): Driver {
  function lists(name: string): boolean {
    return runtime.has(name) || development.has(name);
  }
  const sql = SQL_DRIVERS.some(lists);
  if (lists(MONGO_DRIVER)) {
    return sql ? 'several' : 'mongodb';
  }
  return sql ? 'sql' : UNKNOWN;
}

function nearestDriver(fileDirectory: string): Driver {
  const pending = new Set([fileDirectory]);
  for (const directory of pending) {
    const manifest = nearestManifest(directory);
    const driver = manifest?.kind === 'manifest' ? driverOf(manifest) : UNKNOWN;
    if (manifest === undefined || driver !== UNKNOWN) {
      return driver;
    }
    pending.add(path.dirname(path.dirname(manifest.file)));
  }
  return UNKNOWN;
}

export function configuredStrategy(fileDirectory: string): LoadStrategy {
  const driver = nearestDriver(fileDirectory);
  if (driver === 'mongodb') {
    return 'never-joined';
  }
  const manifest = nearestManifest(fileDirectory);
  if (manifest?.kind !== 'manifest') {
    return VERSION_DEFAULT;
  }
  const directory = path.dirname(manifest.file);
  const settings = CONFIGS.flatMap((name) => [...configText(directory, name).matchAll(SETTING)]);
  if (settings.length === 0) {
    return driver === 'several' ? 'not-joined' : VERSION_DEFAULT;
  }
  return settings.every(({ groups }) => JOINED.test(groups?.['value'] ?? ''))
    ? 'joined'
    : 'not-joined';
}

export function findJoinsByDefault(fileDirectory: string, declaringFile: string): boolean {
  const strategy = configuredStrategy(fileDirectory);
  return strategy === VERSION_DEFAULT
    ? behaviourBesideDeclaration('mikro-orm/find-joins-collections', declaringFile) === 'holds'
    : strategy === 'joined';
}
