import { afterEach, describe, expect, it } from 'vitest';
import {
  project,
  removeProjects,
  resource,
  sourceRoots,
  readSpringConfigFindings,
} from '../__tests__/spring-config-projects.mts';
import { jpaModules } from '../../reporting/spring-config/spring-config-findings.mts';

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

describe('open-in-view in a build of several modules', () => {
  const unset = 'spring.application.name=demo';
  const files = {
    'web/src/main/java/demo/Order.java': 'package demo;\nimport jakarta.persistence.Entity;\n',
    'web/src/main/resources/application.properties': unset,
    'consumer/src/main/resources/application.properties': unset,
  };

  function moduleOf(name: string, jar: string): unknown {
    return {
      manifest: {
        sourceRoots: [`${name}/src/main/java`],
        resourceRoots: [`${name}/src/main/resources`],
        springClasspath: [`/m2/${jar}`],
      },
    };
  }

  function reported(modules: readonly unknown[]): string[] {
    return readSpringConfigFindings(project(files), {
      sourceRoots: ['web/src/main/java'],
      resourceRoots: ['consumer/src/main/resources', 'web/src/main/resources'],
      springClasspath: ['/m2/hibernate-core-6.6.4.jar'],
      jpaModules: jpaModules(modules),
    })
      .filter(({ rule }) => rule === 'open-in-view')
      .map(({ path }) => path);
  }

  it('judges only the configuration of the modules that have a JPA provider', () => {
    const modules = [
      moduleOf('consumer', 'spring-kafka-3.3.0.jar'),
      moduleOf('web', 'hibernate-core-6.6.4.jar'),
    ];

    expect(reported(modules)).toEqual(['web/src/main/resources/application.properties']);
  });

  it('keeps the whole build when every module has one', () => {
    expect(jpaModules([moduleOf('web', 'hibernate-core-6.6.4.jar')])).toBeUndefined();
  });
});
