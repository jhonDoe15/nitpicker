import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { lazyStartupFacts } from './startup-only.mts';

const { temporaryRoot } = useGitFixtures();
const MAIN = 'src/main/java';

function atStartup(files: Readonly<Record<string, string>>): Record<string, boolean> {
  const root = temporaryRoot('plugin-hooks-');
  const paths = Object.keys(files).map((name) => `${MAIN}/quokka/${name}.java`);
  writeFiles(
    root,
    Object.fromEntries(Object.values(files).map((text, index) => [String(paths[index]), text])),
  );
  const facts = lazyStartupFacts({ projectRoot: root, sourceRoots: [MAIN] })();
  return Object.fromEntries(
    Object.entries(files).map(([name, text], index) => [
      name,
      facts.atStartup(
        String(paths[index]),
        text.split('\n').findIndex((l) => l.includes('= 1')) + 1,
      ),
    ]),
  );
}

function plugin(name: string, header: string, method: string, rest = ''): string {
  return `package quokka;
import play.PlayPlugin;
public class ${name} ${header} {
  static int gear;
  ${method} {
    gear = 1;
  }
  ${rest}
}
`;
}

const START = '@Override public void afterApplicationStart()';
const DIRECT = 'extends PlayPlugin';

describe('Play plugin start hooks', () => {
  it('counts the start methods of a direct PlayPlugin subclass', () => {
    const files = {
      Loader: plugin('Loader', DIRECT, START),
      Booter: plugin('Booter', 'extends play.PlayPlugin', 'public void onApplicationStart()'),
    };

    expect(atStartup(files)).toEqual({ Loader: true, Booter: true });
  });

  it('does not count the registration in play.plugins as a caller', () => {
    const root = temporaryRoot('plugin-registry-');
    const file = `${MAIN}/quokka/Listed.java`;
    writeFiles(root, {
      [file]: plugin('Listed', DIRECT, START),
      [`${MAIN}/play.plugins`]: '100:quokka.Listed',
    });

    expect(lazyStartupFacts({ projectRoot: root, sourceRoots: [MAIN] })().atStartup(file, 6)).toBe(
      true,
    );
  });

  it('keeps every other method, supertype and hook that other code calls', () => {
    const files = {
      Request: plugin('Request', DIRECT, '@Override public void beforeInvocation()'),
      Indirect: plugin('Indirect', 'extends Loader', START),
      Listening: plugin('Listening', `${DIRECT} implements Runnable`, START),
      Bounded: plugin('Bounded', '<T extends PlayPlugin>', START),
      Argument: plugin('Argument', DIRECT, 'public void onApplicationStart(int times)'),
      Threaded: plugin('Threaded', DIRECT, START, '').replace(
        'gear = 1;',
        'gear = 1; new Thread(null).start();',
      ),
      Called: plugin(
        'Called',
        DIRECT,
        'public void onApplicationStart()',
        'void reload() { onApplicationStart(); }',
      ),
    };

    expect(Object.values(atStartup(files))).not.toContain(true);
  });
});

describe('a Play plugin imported by a wildcard', () => {
  it('counts its start methods as run at startup', () => {
    const root = temporaryRoot('plugin-wildcard-');
    const file = `${MAIN}/quokka/Listed.java`;
    writeFiles(root, {
      [file]: plugin('Listed', DIRECT, START).replace('play.PlayPlugin;', 'play.*;'),
      [`${MAIN}/play.plugins`]: '100:quokka.Listed',
    });

    expect(lazyStartupFacts({ projectRoot: root, sourceRoots: [MAIN] })().atStartup(file, 6)).toBe(
      true,
    );
  });
});

function job(name: string, annotation: string, rest = ''): string {
  return `package quokka;
import play.jobs.Job;
import play.jobs.OnApplicationStart;
${annotation}
public class ${name} extends Job {
  static int gear;
  @Override public void doJob() {
    gear = 1;
  }
  ${rest}
}
`;
}

describe('Play application-start jobs', () => {
  it('counts the job that runs before requests', () => {
    expect(atStartup({ Seeder: job('Seeder', '@OnApplicationStart') })).toEqual({ Seeder: true });
  });

  it('keeps asynchronous, scheduled, unmarked and constructed jobs', () => {
    const files = {
      Later: job('Later', '@OnApplicationStart(async = true)'),
      Repeating: job('Repeating', '@OnApplicationStart @play.jobs.Every("1h")'),
      Plain: job('Plain', ''),
      Rescheduled: job('Rescheduled', '@OnApplicationStart', 'void again() { this.in(30); }'),
      Escaping: job(
        'Escaping',
        '@OnApplicationStart',
        'void share(Pool pool) { pool.take(this); }',
      ),
      Again: job('Again', '@OnApplicationStart', 'static void rerun() { new Again().now(); }'),
      Parent: job('Parent', '@OnApplicationStart', 'void again() { super.in(30); }'),
      Outer: job('Outer', '@OnApplicationStart', 'void again() { Outer.this.in(30); }'),
      Deferred: job('Deferred', '@OnApplicationStart(async = Settings.ASYNC)'),
    };

    expect(Object.values(atStartup(files))).not.toContain(true);
  });
});
