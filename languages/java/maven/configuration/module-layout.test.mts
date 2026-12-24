import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { childAt, parseXml } from '../../../../shared/ingest/report-records.mts';
import { layoutOf } from './module-layout.mts';
import { pluginsOf } from './pom-elements.mts';

const BASEDIR = '/nitpicker-absent-module';

function layout(build: string) {
  const project = parseXml(`<project><build>${build}</build></project>`);
  return layoutOf({
    build: childAt(project, 'build'),
    plugins: pluginsOf(project),
    basedir: BASEDIR,
    buildDirectory: path.join(BASEDIR, 'target'),
  });
}

describe('the folders a POM declares for a module', () => {
  it('reads each resource directory and skips a resource that names none', () => {
    const resources =
      '<resources><resource><filtering>true</filtering></resource>' +
      '<resource><directory>config</directory></resource></resources>';

    expect(layout(resources).resourceRoots).toEqual([path.join(BASEDIR, 'config')]);
  });

  it('reads each Groovy test source directory and skips a test source that names none', () => {
    const plugin =
      '<plugins><plugin><groupId>org.codehaus.gmavenplus</groupId>' +
      '<artifactId>gmavenplus-plugin</artifactId><configuration><testSources>' +
      '<testSource><includes/></testSource>' +
      '<testSource><directory>src/spec/groovy</directory></testSource>' +
      '</testSources></configuration></plugin></plugins>';

    expect(layout(plugin).testSourceRoots).toEqual([
      path.join(BASEDIR, 'src/test/java'),
      path.join(BASEDIR, 'src/spec/groovy'),
    ]);
  });
});
