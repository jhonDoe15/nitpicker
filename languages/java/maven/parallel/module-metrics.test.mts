import { chmodSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { callUntyped } from '../../adapters/typed/java-values.mts';
import { runStructure } from './module-metrics.mts';

const projectWith = useTempProjects('nitpicker-module-metrics-');

describe('runStructure', () => {
  it('lets the engine write the reports and starts no JDK tool', () => {
    const root = projectWith({ 'src/main/java/A.java': 'class A {}\n', 'reports/keep': '' });
    const binary = path.join(root, 'nitpicker-engine');
    writeFileSync(binary, '#!/bin/sh\nprintf "[]\n" > "$3"\nprintf "{}\n" > "$5"\n');
    chmodSync(binary, 0o755);
    const reportDir = path.join(root, 'reports');
    const module = {
      coordinates: 'g:a:1',
      packaging: 'jar',
      basedir: root,
      buildDirectory: path.join(root, 'target'),
      sourceRoots: [path.join(root, 'src/main/java')],
    };

    callUntyped(runStructure, {
      module,
      reportDir,
      configs: {},
      environment: { NITPICKER_ENGINE: binary },
    });

    expect(readdirSync(reportDir).sort()).toEqual([
      'classes.json',
      'keep',
      'structure-engine-log.txt',
      'structure.json',
    ]);
    expect(readFileSync(path.join(reportDir, 'structure.json'), 'utf8')).toBe('[]\n');
    expect(readFileSync(path.join(reportDir, 'classes.json'), 'utf8')).toBe('{}\n');
  });
});
