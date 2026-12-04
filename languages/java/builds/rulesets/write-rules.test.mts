import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { GRADLE_DIRECTORY } from '../java-build.mts';
import { withGuardChecks } from '../checkstyle/checkstyle-config.mts';
import { scopedRuleset } from './pmd-rulesets.mts';
import { STRUCTURE_ENGINE_LOG } from '../structure/structure-engine.mts';
import { main, PMD_RULESETS_LIST, writeRules } from './write-rules.mts';

const roots: string[] = [];

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('write-rules', () => {
  it('writes the PMD guard rulesets of a plan file and lists them for the init script', () => {
    const reportDir = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(reportDir);
    const plan = path.join(reportDir, 'pmd-plan.json');
    writeFileSync(
      plan,
      JSON.stringify({
        reportDir,
        testDirectories: [],
        compiler: { release: null, source: '11', target: '11', encoding: null, args: [] },
      }),
    );

    main(['pmd-guards', plan]);

    expect(readFileSync(path.join(reportDir, PMD_RULESETS_LIST), 'utf8').split(',')).toEqual([
      path.join(reportDir, 'pmd-guards-main.xml'),
    ]);
    expect(readFileSync(path.join(reportDir, 'pmd-guards-main.xml'), 'utf8')).toBe(
      scopedRuleset(
        'nitpicker-guards-main',
        path.join(GRADLE_DIRECTORY, 'rules/guards-ruleset.xml'),
        {
          directories: [],
          skipped: ['InstanceofThenCast', 'CollectorsToList'],
        },
      ),
    );
  });

  it('merges the guard checks into the Checkstyle config of a plan file', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(directory);
    const source = path.join(directory, 'source.xml');
    const output = path.join(directory, 'out', 'checkstyle.xml');
    mkdirSync(path.dirname(output));
    writeFileSync(source, '<module name="Checker"><module name="TreeWalker"></module></module>');
    const plan = path.join(directory, 'plan.json');
    writeFileSync(plan, JSON.stringify({ source, output, files: ['checkstyle-all.xml'] }));

    main(['checkstyle-guards', plan]);

    expect(readFileSync(output, 'utf8')).toBe(
      withGuardChecks(readFileSync(source, 'utf8'), ['checkstyle-all.xml']),
    );
  });

  it('lets the engine write the structure reports of a plan file', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(directory);
    const stub = path.join(directory, 'nitpicker-engine');
    writeFileSync(
      stub,
      '#!/bin/sh\nprintf "[]" > "$3"\nprintf \'{"files":{},"classes":[]}\' > "$5"\n',
    );
    chmodSync(stub, 0o755);
    vi.stubEnv('NITPICKER_ENGINE', stub);
    const structure = path.join(directory, 'structure.json');
    const classes = path.join(directory, 'classes.json');
    const plan = path.join(directory, 'plan.json');
    writeFileSync(
      plan,
      JSON.stringify({ structure, classes, projectDir: directory, roots: ['src/main/java'] }),
    );

    main(['structure-engine', plan]);

    expect(readFileSync(structure, 'utf8')).toBe('[]');
    expect(readFileSync(classes, 'utf8')).toBe('{"files":{},"classes":[]}');
    expect(readFileSync(path.join(directory, STRUCTURE_ENGINE_LOG), 'utf8')).toBe(
      'the engine wrote these reports\n',
    );
  });

  it('rejects an unknown kind', () => {
    expect(() => {
      writeRules('spotbugs', {});
    }).toThrow(new Error('unknown rule configuration kind: spotbugs'));
  });
});
