import { existsSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import {
  engineCandidates,
  findEngine,
  type EngineHost,
} from '../../shared/engine/engine-binary.mts';

const BUILD = '(cd engine && CARGO_PROFILE_RELEASE_LTO=false cargo build --release)';
const INPUT_SEPARATOR = /(?<!\\) /u;

type Environment = Readonly<Record<string, string | undefined>>;

function modifiedAt(file: string): number {
  return statSync(file, { throwIfNoEntry: false })?.mtimeMs ?? 0;
}

function buildInputs(binary: string): string[] {
  const list = `${binary.replace(/\.exe$/u, '')}.d`;
  if (!existsSync(list)) {
    return [];
  }
  const [, inputs = ''] = readFileSync(list, 'utf8').split(/:\s/u);
  return inputs
    .trim()
    .split(INPUT_SEPARATOR)
    .map((file) => file.replaceAll('\\ ', ' '));
}

function missingWarning(host: EngineHost): string {
  const places = engineCandidates(host).map((file) => path.relative(host.root, file));
  return (
    `No engine binary in ${places.join(' or ')}. Tests that pass their own environment look only there, ` +
    `not at NITPICKER_ENGINE or a debug build, so the engine checks they test find nothing. Run: ${BUILD}`
  );
}

function changedInputWarnings(binary: string): string[] {
  const built = modifiedAt(binary);
  const changed = buildInputs(binary).find((file) => modifiedAt(file) > built);
  return changed === undefined
    ? []
    : [
        `The engine binary ${binary} is older than ${changed}, so engine tests can fail on code that is right. Build it again, for a release build with: ${BUILD}`,
      ];
}

function hiddenBuildWarnings(host: EngineHost): string[] {
  const [packaged = '', release = ''] = engineCandidates(host);
  return host.exists(packaged) && modifiedAt(packaged) < modifiedAt(release)
    ? [`The engine binary ${packaged} is used before the newer ${release}. Delete it.`]
    : [];
}

export function engineWarnings(environment: Environment, host: EngineHost): string[] {
  const fallback = findEngine({}, host);
  const chosen = findEngine(environment, host);
  const binaries = new Set([fallback, chosen].filter((binary) => binary !== undefined));
  return [
    ...(fallback === undefined ? [missingWarning(host)] : []),
    ...hiddenBuildWarnings(host),
    ...[...binaries].flatMap(changedInputWarnings),
  ];
}
