import { PACKAGE_ROOT } from '../../tooling/tool-resolution.mts';
import { fieldOf, numberOr, textOf } from '../../../shared/values/readers.mts';
import { typescriptRuntime } from '../../languages/typescript-runtime.mts';
import { minimumOf } from './peer-pins.mts';
import { satisfiesRange } from './version-range.mts';

export type PeerVersions = { readonly installed?: unknown; readonly declared?: unknown };

const FIRST_VERSION = /(?<major>\d+)(?:\.(?<minor>\d+))?(?:\.(?<patch>\d+))?/u;
const PEER_RANGES = fieldOf(typescriptRuntime.readManifest(PACKAGE_ROOT), 'peerDependencies');
const redirects: (versions: NodeJS.ProcessVersions) => boolean = typescriptRuntime.supportsRedirect;

function versionParts(text: unknown): number[] {
  const found = FIRST_VERSION.exec(String(text))?.groups;
  return [found?.['major'], found?.['minor'], found?.['patch']]
    .filter((part) => part !== undefined)
    .map(Number);
}

function declaredVersionParts(declared: unknown): number[] {
  const protocol = /^(?<name>[\w+-]+):/u.exec(String(declared))?.groups?.['name'];
  return protocol === undefined || protocol === 'npm' ? versionParts(declared).slice(0, 2) : [];
}

function isAtLeast(version: readonly number[], minimum: readonly number[]): boolean {
  const index = version.findIndex((part, position) => part !== (minimum[position] ?? 0));
  return index === -1 || numberOr(version[index], 0) > (minimum[index] ?? 0);
}

export function supportedRange(name: string): unknown {
  return fieldOf(PEER_RANGES, name);
}

export function rangeOn(name: string, nodeVersion: string): unknown {
  return name === 'typescript' && !redirects({ ...process.versions, node: nodeVersion })
    ? `>=${typescriptRuntime.OLDEST_DRIVEN_TYPESCRIPT}`
    : supportedRange(name);
}

export function isSupported(
  name: string,
  { installed, declared }: PeerVersions,
  range: unknown = supportedRange(name),
): boolean {
  const minimum = versionParts(range);
  const version =
    installed === undefined ? declaredVersionParts(declared) : versionParts(installed);
  const floor = minimumOf(range);
  const prerelease = installed !== undefined && /^\d+\.\d+\.\d+-/u.test(textOf(installed));
  if (prerelease && floor !== undefined) {
    return satisfiesRange(textOf(installed), `>=${floor}`);
  }
  return version.length === 0 || minimum.length === 0 || isAtLeast(version, minimum);
}
