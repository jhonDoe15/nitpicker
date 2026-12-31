import { chmodSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { findEngine } from '../../../engine/engine-binary.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import { engineMigrationFindings } from './engine-migrations.mts';

const { createGitRepository } = useGitFixtures();

const POM = '<groupId>org.postgresql</groupId>';
const FIRST = 'db/migration/V1__orders.sql';
const NEXT = 'db/migration/V2__region.sql';
const ORDERS = 'create table orders (id bigint);\n';

function trees(headFiles: Record<string, string>) {
  const base = { 'pom.xml': POM, [FIRST]: ORDERS };
  return {
    projectRoot: createGitRepository(headFiles).root,
    files: Object.keys(headFiles),
    baselineRoot: createGitRepository(base).root,
    baseFiles: Object.keys(base),
  };
}

describe('engine migration rules', () => {
  it.skipIf(findEngine(engineEnvironment()) === undefined)('reports what the engine finds', () => {
    const findings = engineMigrationFindings(
      'repository-hygiene',
      trees({
        'pom.xml': POM,
        [FIRST]: 'create table orders (id int);\n',
        [NEXT]: 'alter table orders add column region text not null;\n',
      }),
    );
    expect(findings.map(({ rule, path }) => [rule, path])).toEqual([
      ['migration-not-null', NEXT],
      ['migration-changed', FIRST],
    ]);
    expect(findings[0]?.identity).toBe(
      `migration-not-null|${NEXT}|Adding the NOT NULL column region to orders without a default ` +
        'fails as soon as the table has a row. Give it a DEFAULT, or add it nullable, ' +
        'fill it and then set NOT NULL.',
    );
  });

  it.skipIf(process.platform === 'win32')(
    'fails with an engine that does not know the command',
    () => {
      const older = createGitRepository({
        engine: "#!/bin/sh\necho 'nitpicker-engine: unknown command migrations' >&2\nexit 2\n",
      }).root;
      chmodSync(path.join(older, 'engine'), 0o755);
      const given = trees({ 'pom.xml': POM, [FIRST]: 'select 2;\n' });
      const binary = path.join(older, 'engine');
      expect(() => engineMigrationFindings('repository-hygiene', given, binary)).toThrow(
        'nitpicker-engine migrations failed: nitpicker-engine: unknown command migrations',
      );
    },
  );

  it.skipIf(findEngine(engineEnvironment()) === undefined)('numbers repeated findings', () => {
    const add = 'alter table orders add column region text not null;\n';
    const given = trees({ 'pom.xml': POM, [FIRST]: ORDERS, [NEXT]: add + add });
    const identities = engineMigrationFindings('repository-hygiene', given).map(
      ({ identity }) => identity,
    );
    expect(identities).toHaveLength(2);
    expect(new Set(identities).size).toBe(2);
  });

  it('reports nothing without a base', () => {
    const given = trees({ 'pom.xml': POM, [FIRST]: 'select 2;\n' });
    const alone = { projectRoot: given.projectRoot, files: given.files };
    expect(engineMigrationFindings('repository-hygiene', alone)).toEqual([]);
  });
});
