import { execFileSync } from 'node:child_process';
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { temporaryRootMaker } from '../../../../core/test-support/temporary-roots.mts';

const JAVAC = process.env['JAVA_HOME']
  ? path.join(process.env['JAVA_HOME'], 'bin', 'javac')
  : 'javac';
const JAVA = process.env['JAVA_HOME'] ? path.join(process.env['JAVA_HOME'], 'bin', 'java') : 'java';
const DESIGN = path.join(GRADLE_DIRECTORY, 'design');
const HARNESS = `
import java.nio.file.Path;
public class Probe {
  public static void main(String[] args) {
    Path root = Path.of(args[0]);
    System.out.println(nitpicker.designfacts.facts.Lombok.disabledBy(root, root));
  }
}
`;
const makeRoot = temporaryRootMaker('nitpicker-lombok-encoding-');

function disabled(config: Buffer): string {
  const root = makeRoot();
  const project = path.join(root, 'project');
  mkdirSync(project);
  writeFileSync(path.join(project, 'lombok.config'), config);
  writeFileSync(path.join(root, 'Probe.java'), HARNESS);
  const sources = readdirSync(DESIGN, { recursive: true, encoding: 'utf8' })
    .filter((name) => name.endsWith('.java'))
    .map((name) => path.join(DESIGN, name));
  const classes = path.join(root, 'classes');
  execFileSync(JAVAC, ['-d', classes, ...sources, path.join(root, 'Probe.java')], {
    timeout: 60_000,
  });
  return execFileSync(JAVA, ['-cp', classes, 'Probe', project], {
    encoding: 'utf8',
    timeout: 20_000,
  }).trim();
}

describe('lombok.config encoding', () => {
  it('reads a Latin-1 config without treating it as unreadable', () => {
    expect(
      disabled(Buffer.from('# caf\xe9\nlombok.addLombokGeneratedAnnotation = true\n', 'latin1')),
    ).toBe('false');
  });

  it('still detects renamed accessors in a Latin-1 config', () => {
    expect(disabled(Buffer.from('# caf\xe9\nlombok.accessors.chain = true\n', 'latin1'))).toBe(
      'true',
    );
  });
});
