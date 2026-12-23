import { realpathSync } from 'node:fs';
import path from 'node:path';
import { CONFIG_FILE_NAME } from '../../shared/config.mts';
import { findEngine } from '../../shared/engine/engine-binary.mts';
import { resolveCacheStore } from '../diff/cache/cache-stores.mts';
import { resolveBase } from '../diff/git/repository/base-ref.mts';
import { runGit } from '../diff/git/repository/command.mts';
import { applyDisable } from '../configuration/config.mts';
import { assertEnvironmentSettings } from '../configuration/environment/environment-settings.mts';
import { misnamedConfigNotes } from '../configuration/environment/misnamed-config.mts';
import { presetAnalyzers } from '../configuration/preset-analyzers.mts';
import { assertProjectPeers } from '../init/preflight/project-peers.mts';
import { probeBinary } from '../tooling/native-binary/probe.mts';
import { isFile } from '../../shared/filesystem.mts';
import { textOf } from '../../shared/values/readers.mts';
import { checked, ok } from './doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from './doctor-types.mts';

const ENGINE_VARIABLE = 'NITPICKER_ENGINE';
const OWN_PREFIX = 'NITPICKER_';
const SET_BY_NITPICKER = new Set(['NITPICKER_RUN_MEMORY_MB']);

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
    const { baseRef } = resolveBase({
      repositoryRoot: realpathSync(top.trim()),
      explicitBase: undefined,
      configuredBase: config.base,
      environment,
      staged: false,
    });
    return ok(textOf(baseRef));
  });
}

function engineCheck({ environment }: DoctorProject): DoctorCheck {
  return checked('engine', ENGINE_VARIABLE, () => {
    const engine = findEngine(environment);
    if (engine === undefined) {
      const why =
        environment[ENGINE_VARIABLE] === 'off'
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
    checked('node', undefined, () => ok(process.versions.node)),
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
