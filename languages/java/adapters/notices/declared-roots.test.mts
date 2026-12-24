import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { declaredSourceRoots } from './declared-roots.mts';

const trees = scratchTrees('nitpicker-declared-roots-');
const ADDED = "sourceSets { main { java { srcDir 'extra' } } }\n";
const FILTERED = "test { exclude '**/Slow*' }\n";

describe('declaredSourceRoots', () => {
  it('reads the build files of the checkout, not those under sources or test folders', () => {
    const root = trees({
      'build.gradle': `${ADDED}${FILTERED}`,
      'fixtures/build.gradle': ADDED.replace('extra', 'fixture'),
      'target/build.gradle': ADDED.replace('extra', 'built'),
    });
    execFileSync('git', ['init', '-q'], { cwd: root, timeout: 30_000 });

    expect(declaredSourceRoots(root)).toEqual([
      'src/main/java',
      'src/main/kotlin',
      'extra',
      'src/test/java',
      'src/test/kotlin',
    ]);
  });

  it('finds none where the project folder does not exist', () => {
    expect(declaredSourceRoots(path.join(trees({}), 'gone'))).toEqual([]);
  });
});
