import { expect, it } from 'vitest';
import type { Dependency, MavenModule } from '../typed/maven-values.mts';
import { runtimeModules } from './runtime-modules.mts';

function dependency(artifactId: string, options: Partial<Dependency> = {}): Dependency {
  const { type = 'jar', scope = 'compile', classifier } = options;
  const { file = `/work/${artifactId}/target/classes` } = options;
  return { groupId: 'demo', artifactId, type, scope, classifier, file };
}

function module(name: string): MavenModule {
  const basedir = `/work/${name}`;
  return { coordinates: `demo:${name}`, packaging: 'jar', basedir, buildDirectory: basedir };
}

it('lists the modules whose main classes run, in class path order', () => {
  const listed = [
    dependency('b'),
    dependency('guava'),
    dependency('a', { scope: 'runtime' }),
    dependency('stub', { scope: 'provided' }),
    dependency('fixtures', { scope: 'test' }),
    dependency('fixtures', { type: 'test-jar' }),
    dependency('fixtures', { classifier: 'tests' }),
    dependency('fixtures', { type: 'war' }),
    dependency('fixtures', { file: '/m2/fixtures-0.9.jar' }),
  ];
  const built = ['a', 'b', 'stub', 'fixtures'].map(module);

  expect(runtimeModules(listed, { projectRoot: '/work', built })).toEqual(['b', 'a']);
});
