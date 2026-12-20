import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { GRADLE_DIRECTORY, readPinnedTools } from '../../../../catalog/java-build.mts';
import { pmdSafeRulesets } from './pmd-safe.mts';

const SOURCE = `import org.springframework.stereotype.Service;
import org.springframework.beans.factory.annotation.Autowired;
import jakarta.annotation.PostConstruct;
@Service class Sample {
  @Autowired private Object injected;
  private int ready;
  private int mixed;
  private int count;
  private int initial = 1;
  @PostConstruct void init() { this.ready = 1; mixed = 2; }
  public void change() { mixed++; this.count = 3; }
}
class Helpers {
  Helpers() { first(); this.direct(); }
  private void first() { java.net.http.HttpClient.newHttpClient(); }
  private void direct() { java.net.http.HttpClient.newHttpClient(); }
  @org.springframework.context.annotation.Bean
  Object factory() { second(); shared(); return new Object(); }
  private void second() { java.net.http.HttpClient.newHttpClient(); }
  public void afterSingletonsInstantiated() { Runnable task = this::third; }
  private void third() { java.net.http.HttpClient.newHttpClient(); }
  public void other() { shared(); }
  private void shared() { java.net.http.HttpClient.newHttpClient(); }
  private void unused() { java.net.http.HttpClient.newHttpClient(); }
  @org.springframework.context.annotation.Bean(initMethod = "warm")
  Loader loader() { return new Loader(); }
}
class Loader {
  void warm() { java.net.http.HttpClient.newHttpClient(); }
}
class Other {
  void warm() { java.net.http.HttpClient.newHttpClient(); }
}`;

const BUILD = `repositories { mavenCentral() }
configurations { probe }
dependencies {
  probe 'net.sourceforge.pmd:pmd-java:${String(readPinnedTools()['pmd'])}'
  probe 'net.sourceforge.pmd:pmd-cli:${String(readPinnedTools()['pmd'])}'
  probe 'org.springframework:spring-context:6.2.10'
  probe 'jakarta.annotation:jakarta.annotation-api:2.1.1'
}
tasks.register('checkFallback', JavaExec) {
  classpath = configurations.probe
  mainClass = 'net.sourceforge.pmd.cli.PmdCli'
  args 'check', '--no-cache', '--no-progress', '--no-fail-on-violation',
    '-d', 'Sample.java', '-R', 'pmd-safe-spring-ruleset.xml', '-r', 'rows.txt', '-f', 'text'
}`;

describe.skipIf(process.env['NITPICKER_JAVA_E2E'] !== '1')('Spring rules on PMD', () => {
  const projectWith = useTempProjects('nitpicker-spring-fallback-');

  it('distinguishes setup from public writes and shared or unused helpers', () => {
    const root = projectWith({
      'settings.gradle': '',
      'build.gradle': BUILD,
      'Sample.java': SOURCE,
    });
    pmdSafeRulesets([path.join(GRADLE_DIRECTORY, 'spring-ruleset.xml')], root);
    const result = spawnSync(
      process.env['NITPICKER_GRADLE'] ?? 'gradle',
      ['--quiet', 'checkFallback'],
      {
        cwd: root,
        encoding: 'utf8',
        timeout: 180_000,
      },
    );
    expect(result.error).toBeUndefined();
    expect(result.status, result.stderr).toBe(0);
    const report = readFileSync(path.join(root, 'rows.txt'), 'utf8');
    expect(
      [...report.matchAll(/Sample\.java:(\d+):\s+SpringImmutableBeans:/gu)].map((row) => row[1]),
    ).toEqual(['7', '8', '9']);
    expect(
      [...report.matchAll(/Sample\.java:(\d+):\s+SpringHttpClientPerCall:/gu)].map((row) => row[1]),
    ).toEqual(['23', '24', '32']);
  }, 200_000);
});
