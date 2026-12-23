import { readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { CONFIG_FILE_NAME } from '../../shared/config.mts';
import { findEngine } from '../../shared/engine/engine-binary.mts';
import { resolveCacheStore } from '../diff/cache/cache-stores.mts';
import { resolveBase } from '../diff/git/repository/base-ref.mts';
import { resolveComparison } from '../diff/git/repository/git.mts';
import { runGit } from '../diff/git/repository/command.mts';
import { applyDisable } from '../configuration/config.mts';
import { assertEnvironmentSettings } from '../configuration/environment/environment-settings.mts';
import { misnamedConfigNotes } from '../configuration/environment/misnamed-config.mts';
import { presetAnalyzers } from '../configuration/preset-analyzers.mts';
import { assertProjectPeers } from '../init/preflight/project-peers.mts';
import { probeBinary } from '../tooling/native-binary/probe.mts';
import { PACKAGE_ROOT } from '../tooling/tool-resolution.mts';
import { isFile } from '../../shared/filesystem.mts';
import { fieldOf, textOf } from '../../shared/values/readers.mts';
import { checked, ok } from './doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from './doctor-types.mts';

const ENGINE_VARIABLE = 'NITPICKER_ENGINE';
const OWN_PREFIX = 'NITPICKER_';
const SET_BY_NITPICKER = new Set(['NITPICKER_RUN_MEMORY_MB']);

function versionParts(version: string): readonly number[] {
  return (/(\d+)(?:\.(\d+))?/u.exec(version) ?? []).slice(1).map((part) => Number(part || 0));
}

function nodeCheck(): DoctorCheck {
  return checked('node', undefined, () => {
    const manifest: unknown = JSON.parse(
      readFileSync(path.join(PACKAGE_ROOT, 'package.json'), 'utf8'),
    );
    const wanted = textOf(fieldOf(fieldOf(manifest, 'engines'), 'node'));
    const [major = 0, minor = 0] = versionParts(wanted);
    const [running = 0, runningMinor = 0] = versionParts(process.versions.node);
    return running > major || (running === major && runningMinor >= minor)
      ? ok(process.versions.node)
      : { status: 'problem', found: `${process.versions.node}; nitpicker needs ${wanted}` };
  });
}

function configCheck({ projectRoot, config }: DoctorProject): DoctorCheck {
  return checked('config', `"preset" in ${CONFIG_FILE_NAME}`, () => {
    const preset = config.preset ?? 'typescript';
    const misnamed = misnamedConfigNotes(projectRoot).join(' ');
    if (misnamed !== '') {
      return { status: 'skipped', found: `${misnamed} Preset ${preset} is used.` };
    }
    const file = isFile(path.join(projectRoot, CONFIG_FILE_NAME)) ? CONFIG_FILE_NAME : 'no config';
    return ok(`${file}, preset ${preset}`);
  });
}

function baseCheck({ projectRoot, config, environment }: DoctorProject): DoctorCheck {
  return checked('base', '--base <ref>, or "base" in the config', () => {
    const top = textOf(runGit(projectRoot, ['rev-parse', '--show-toplevel']));
    const repositoryRoot = realpathSync(top.trim());
    const { baseRef } = resolveBase({
      repositoryRoot,
      explicitBase: undefined,
      configuredBase: config.base,
      environment,
      staged: false,
    });
    const { mergeBaseSha } = resolveComparison(repositoryRoot, textOf(baseRef));
    return ok(`${textOf(baseRef)} (merge base ${mergeBaseSha.slice(0, 9)})`);
  });
}

function engineCheck({ environment }: DoctorProject): DoctorCheck {
  return checked('engine', ENGINE_VARIABLE, () => {
    const engine = findEngine(environment);
    if (engine === undefined) {
      const chosen = environment[ENGINE_VARIABLE] ?? '';
      if (chosen !== '' && chosen !== 'off') {
        return { status: 'problem', found: `${chosen} is not a file` };
      }
      const why =
        chosen === 'off'
          ? `turned off by ${ENGINE_VARIABLE}`
          : `no binary for ${process.platform}-${process.arch}`;
      return { status: 'skipped', found: `${why}; the rules that run on the engine do not run` };
    }
    const probe = probeBinary(engine);
    return probe.usable
      ? ok(engine)
      : { status: 'problem', found: `${engine} cannot start: ${probe.reason}` };
  });
}

function cacheCheck({ projectRoot, environment }: DoctorProject): DoctorCheck {
  return checked('findings cache', 'NITPICKER_CACHE_DIR', () => {
    const { store, warnings } = resolveCacheStore({ projectRoot, environment: { ...environment } });
    return warnings.length > 0
      ? { status: 'skipped', found: warnings.join(' ') }
      : ok(store?.directory ?? 'remote only');
  });
}

export function enabledAnalyzers({
  config,
  environment,
}: DoctorProject): ReadonlySet<string> | undefined {
  try {
    const analyzers = applyDisable(presetAnalyzers(config, undefined, environment), config);
    return new Set(analyzers.map(({ name }) => name));
  } catch {
    return undefined;
  }
}

function peerCheck({ projectRoot, config, environment }: DoctorProject): DoctorCheck {
  return checked('peer dependencies', '"disable" in the config', () => {
    assertProjectPeers({
      projectRoot,
      analyzers: applyDisable(presetAnalyzers(config, undefined, environment), config),
      configuredRunner: config.tools?.tests?.runner,
    });
    return ok('everything the analyzers need is installed');
  });
}

function variablesCheck({ environment }: DoctorProject): DoctorCheck {
  const names = Object.keys(environment)
    .filter((name) => name.startsWith(OWN_PREFIX) && !SET_BY_NITPICKER.has(name))
    .toSorted();
  return checked('variables set', undefined, () =>
    ok(names.length === 0 ? 'none' : names.join(', ')),
  );
}

export function coreChecks(project: DoctorProject): readonly DoctorCheck[] {
  return [
    nodeCheck(),
    checked('environment', undefined, () => {
      assertEnvironmentSettings(project.environment);
      return ok('valid');
    }),
    configCheck(project),
    baseCheck(project),
    engineCheck(project),
    cacheCheck(project),
    peerCheck(project),
    variablesCheck(project),
  ];
}
