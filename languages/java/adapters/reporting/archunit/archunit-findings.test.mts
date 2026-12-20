import { mkdirSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { archunitFindings, isDemoModule, springArchFindings } from './archunit-findings.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';

const { temporaryRoot } = useGitFixtures();

function failingReport(className: string): string {
  return `<testsuite name="${className}"><testcase name="layersHold" classname="${className}"><failure message="x"/></testcase></testsuite>`;
}

function project() {
  const root = temporaryRoot('nitpicker-archunit-findings-');
  const reportRoot = path.join(root, 'report');
  mkdirSync(path.join(reportRoot, 'archunit'), { recursive: true });
  mkdirSync(path.join(root, 'src/test/java/demo'), { recursive: true });
  for (const name of ['A', 'B']) {
    writeFileSync(path.join(root, `src/test/java/demo/${name}.java`), `class ${name} {}\n`);
  }
  return {
    reportRoot,
    options: { reportRoot, projectRoot: root, sourceRoots: ['src/test/java'], manifest: {} },
  };
}

describe('isDemoModule', () => {
  it('names smoke-test, sample, example, demo and documentation modules', () => {
    expect(
      [
        'smoke-test/spring-boot-smoke-test-web-jsp',
        'documentation/spring-boot-docs',
        'samples/basic',
        'mall-demo',
        'examples',
        'samples\\basic',
      ].map(isDemoModule),
    ).toEqual([true, true, true, true, true, true]);
  });

  it('leaves product modules and the root module alone', () => {
    expect(
      ['services', 'demographics', 'user-sample-service', 'api-docs', '', undefined].map(
        isDemoModule,
      ),
    ).toEqual([false, false, false, false, false, false]);
  });
});

describe('archunitFindings', () => {
  it('reads the reports in file name order, uppercase names first', () => {
    const { reportRoot, options } = project();
    writeFileSync(path.join(reportRoot, 'archunit', 'a.xml'), failingReport('demo.A'));
    writeFileSync(path.join(reportRoot, 'archunit', 'B.xml'), failingReport('demo.B'));

    expect(archunitFindings(options).map((finding) => fieldOf(finding, 'path'))).toEqual([
      'src/test/java/demo/B.java',
      'src/test/java/demo/A.java',
    ]);
  });

  it('refuses a report that is a link to a file outside its folder', () => {
    const { reportRoot, options } = project();
    const outside = path.join(path.dirname(reportRoot), 'outside.xml');
    writeFileSync(outside, failingReport('demo.A'));
    symlinkSync(outside, path.join(reportRoot, 'archunit', 'linked.xml'));

    expect(() => archunitFindings(options)).toThrow(/is outside/u);
  });
});

describe('springArchFindings', () => {
  it('keeps hand-written and unresolved targets beside a generated schema type', () => {
    const { reportRoot, options } = project();
    const generated = 'build/generated/graphql';
    const written = 'src/main/java';
    const sourceSet = 'src/generated/java';
    const targets = [
      [generated, 'Schema'],
      [sourceSet, 'Model'],
      [written, 'Manual'],
    ] as const;
    for (const [folder, name] of targets) {
      const directory = path.join(options.projectRoot, folder, 'demo/catalog/api/types');
      mkdirSync(directory, { recursive: true });
      writeFileSync(path.join(directory, name + '.java'), 'package demo.catalog.api.types;');
    }
    const violations = ['Schema', 'Model', 'Manual', 'Missing'].map((name) => ({
      rule: 'spring-feature-boundary',
      className: 'demo.A',
      fileName: 'A.java',
      detail: 'demo.catalog.api.types.' + name,
    }));
    writeFileSync(
      path.join(reportRoot, 'spring-arch.json'),
      JSON.stringify({ root: 'demo', violations }),
    );
    const findings = springArchFindings({
      ...options,
      sourceRoots: [...options.sourceRoots, generated, sourceSet, written],
      manifest: { springArch: true, spring: true },
      featureLayout: { layout: {}, modulePath: '' },
    });
    expect(findings).toEqual([
      expect.objectContaining({ identity: 'A|Manual' }),
      expect.objectContaining({ identity: 'A|Missing' }),
    ]);
  });
});
