import { describe, expect, it } from 'vitest';
import type { MemberSetup } from './monorepo-files.mts';
import { type MonorepoPlaced, renderMonorepoReport } from './monorepo-report.mts';

const FAILED: MemberSetup = {
  member: { path: 'web', folder: 'web', absolute: '/r/web', preset: 'typescript', declared: false },
  error: 'broken manifest',
};

const SET_UP: MemberSetup = {
  member: { path: 'api', folder: 'api', absolute: '/r/api', preset: 'java', declared: false },
  project: { family: 'jvm', summary: 'Java, Maven', preset: 'java', notes: ['A note.'] },
};

function report(details: Partial<MonorepoPlaced>): string {
  return renderMonorepoReport({
    layout: { source: 'detected', members: [], entries: [] },
    setups: [SET_UP, FAILED],
    rootConfig: undefined,
    workflow: undefined,
    agents: undefined,
    ci: { workflowFile: '.github/workflows/nitpicker.yml', offered: false },
    offers: { agents: false },
    skillSource: './node_modules/nitpicker',
    ...details,
  });
}

const sections = (text: string) => text.trimEnd().split('\n\n');

describe('renderMonorepoReport', () => {
  it('names a project that could not be set up, and gives one without a config its preset', () => {
    expect(sections(report({})).slice(0, 4)).toEqual([
      'nitpicker init: a monorepo of 2 projects, found from the workspace or build declaration',
      'api: Java, Maven (preset "java")\n  A note.\n  No config of its own needed: the monorepo run gives it the "java" preset.',
      'web: not set up. broken manifest',
      'The projects are found from the workspace or build declaration, so the top config needs no "projects" list.',
    ]);
  });

  it('lists what the peers of a project need under it', () => {
    const peers = { missing: [], uninstalled: [], undeclared: [], installedOnly: [] };

    expect(sections(report({ setups: [{ ...SET_UP, peers }] }))[1]?.split('\n')[2]).toBe(
      '  Nothing to install: every peer nitpicker needs is already there.',
    );
  });

  it('offers a shared config only for several projects', () => {
    const shared =
      'Settings that several projects share can live in one file, such as nitpicker.shared.json, that each project config names with "extends": "../nitpicker.shared.json".';

    expect(sections(report({})).includes(shared)).toBe(true);
    expect(sections(report({ setups: [SET_UP] })).includes(shared)).toBe(false);
  });

  it('says what the top config holds, by where the projects come from', () => {
    const declared = sections(report({ layout: { source: 'declared', members: [], entries: [] } }));
    const written = sections(
      report({ rootConfig: { status: 'created', relative: 'nitpicker.config.json' } }),
    );

    expect([declared[3], written[3]]).toEqual([
      'nitpicker.config.json already lists the projects.',
      'created nitpicker.config.json',
    ]);
  });
});
