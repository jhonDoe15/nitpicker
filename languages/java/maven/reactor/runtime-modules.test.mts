import { mavenModule } from '../test-support/maven-module.mts';
import { expect, it } from 'vitest';
import type { MavenDependency } from '../configuration/maven-classpaths.mts';
import type { MavenModule } from '../typed/maven-values.mts';
import { runtimeModules } from './runtime-modules.mts';

function dependency(artifactId: string, options: Partial<MavenDependency> = {}): MavenDependency {
  const { type = 'jar', scope = 'compile', classifier } = options;
  const { file = `/work/${artifactId}/target/classes` } = options;
  return {
    groupId: 'demo',
    artifactId,
    type,
    scope,
    file,
    ...(classifier === undefined ? {} : { classifier }),
  };
}

function module(name: string): MavenModule {
  const basedir = `/work/${name}`;
  return mavenModule({ coordinates: `demo:${name}`, basedir, buildDirectory: basedir });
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
