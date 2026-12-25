import { describe, expect, it } from 'vitest';
import { designFindings } from '../../design-findings.mts';
import { fixtureRoot } from '../../test-support/design-facts-support.mts';

function passThrough(): string[] {
  return designFindings({
    projectRoot: fixtureRoot('pass-through'),
    listModules: () => [{ dir: '', sourceRoots: ['src/main/java'], published: false }],
    policy: {},
  })
    .filter(({ rule }) => rule === 'pass-through-module')
    .map(({ path: file, location }) => `${file}:${String(location?.line)}`);
}

const PACKAGES = 'src/main/java/shop';

describe('a class whose every method only forwards', () => {
  it('is found when it is public', () => {
    expect(passThrough()).toContain(`${PACKAGES}/open/CatalogService.java:3`);
  });

  it('is found when it and the class behind it are package-private', () => {
    expect(passThrough()).toContain(`${PACKAGES}/hidden/CatalogService.java:3`);
  });

  it.each([
    ['is the public front of package-private code', 'front'],
    ['is the only way to the class behind it', 'narrow'],
    ['carries an annotation', 'annotated'],
    ['adds a check to one method', 'through'],
  ])('is left alone when it %s', (_reason, folder) => {
    expect(passThrough().filter((place) => place.includes(`/${folder}/`))).toEqual([]);
  });
});
