import { afterEach, describe, expect, it } from 'vitest';
import {
  project,
  removeProjects,
  resource,
  sourceRoots,
  readSpringConfigFindings,
} from './__tests__/spring-config-projects.mts';

afterEach(removeProjects);

describe('open-in-view and the runtime classpath', () => {
  const properties = { [resource('application.properties')]: 'spring.application.name=consumer' };

  function reported(springClasspath: readonly string[]): number {
    return readSpringConfigFindings(project(properties), { sourceRoots, springClasspath }).filter(
      ({ rule }) => rule === 'open-in-view',
    ).length;
  }

  it('skips a module that has the JPA annotations but no provider to run them', () => {
    expect(reported(['/m2/spring-boot-3.5.5.jar', '/m2/jakarta.persistence-api-3.1.0.jar'])).toBe(
      0,
    );
  });

  it.each([
    ['/m2/hibernate-core-6.6.4.Final.jar'],
    ['C:\\m2\\spring-data-jpa-3.5.0.jar'],
    ['/m2/eclipselink-4.0.2.jar'],
  ])('reports a module with %s', (jar) => {
    expect(reported(['/m2/spring-boot-3.5.5.jar', jar])).toBe(1);
  });

  it('reports a module whose classpath is not known', () => {
    expect(reported([])).toBe(1);
  });
});
