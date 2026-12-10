import { existsSync, rmSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import {
  STORED_LISTINGS_OFF,
  STORED_LISTINGS_VARIABLE,
} from '../../../shared/project-files/stored/stored-listings.mts';
import { withRunListings } from './run-listings.mts';

const created: string[] = [];

function folderOf(environment: NodeJS.ProcessEnv): string {
  const folder = environment[STORED_LISTINGS_VARIABLE] ?? '';
  created.push(folder);
  return folder;
}

afterEach(() => {
  for (const directory of created.splice(0)) {
    rmSync(directory, { recursive: true, force: true });
  }
});

describe('the listings one run shares', () => {
  it('gives the run one folder that this process and every child it starts see', () => {
    const host: NodeJS.ProcessEnv = {};
    const run = { environment: { OWN: '1' }, spawnEnvironment: { SPAWN: '1' }, other: 'kept' };

    const shared = withRunListings(run, host);

    const folder = folderOf(host);
    expect(existsSync(folder)).toBe(true);
    expect(shared).toEqual({
      environment: { OWN: '1', [STORED_LISTINGS_VARIABLE]: folder },
      spawnEnvironment: { SPAWN: '1', [STORED_LISTINGS_VARIABLE]: folder },
      other: 'kept',
    });
  });

  it('leaves the environment object of the caller as it was', () => {
    const run = { environment: { OWN: '1' }, spawnEnvironment: {} };

    folderOf(withRunListings(run, {}).environment);

    expect(run).toEqual({ environment: { OWN: '1' }, spawnEnvironment: {} });
  });

  it('keeps the environment of the process itself as the environment of the run', () => {
    const host: NodeJS.ProcessEnv = {};

    const shared = withRunListings({ environment: host, spawnEnvironment: {} }, host);

    folderOf(host);
    expect(shared.environment).toBe(host);
  });

  const INHERITED: [NodeJS.ProcessEnv, NodeJS.ProcessEnv, string][] = [
    [{ [STORED_LISTINGS_VARIABLE]: '/from/the/caller' }, {}, '/from/the/caller'],
    [{}, { [STORED_LISTINGS_VARIABLE]: '/from/the/parent' }, '/from/the/parent'],
    [{}, { [STORED_LISTINGS_VARIABLE]: STORED_LISTINGS_OFF }, STORED_LISTINGS_OFF],
  ];

  it.each(INHERITED)('keeps the setting a run inherits: %j %j', (environment, host, inherited) => {
    const spawnEnvironment: NodeJS.ProcessEnv = {};

    const shared = withRunListings({ environment, spawnEnvironment }, host);

    expect([
      shared.environment[STORED_LISTINGS_VARIABLE],
      shared.spawnEnvironment[STORED_LISTINGS_VARIABLE],
      host[STORED_LISTINGS_VARIABLE],
    ]).toEqual([inherited, inherited, inherited]);
  });
});
