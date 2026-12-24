import { describe, expect, it } from 'vitest';
import { PROJECT, useTempProjects } from '../test-support/temp-projects.mts';
import { readFixedDelayFindings } from './fixed-delays.mts';

const projectWith = useTempProjects('nitpicker-jvm-delay-declarations-');

function symbols(file: string, text: string) {
  return readFixedDelayFindings(projectWith({ [file]: text }), {
    projects: [PROJECT],
    kotlin: file.endsWith('.kt'),
  }).map(({ symbol }) => symbol);
}

const kotlin = (text: string) => symbols('src/main/kotlin/Poller.kt', text);
const java = (body: string) =>
  symbols(
    'src/main/java/Poller.java',
    `class Poller {\n  static final int PAUSE = 900;\n${body}\n}\n`,
  );

describe('a Kotlin file without a package line', () => {
  it('reads the constant and the public function declared on its first lines', () => {
    expect(kotlin('const val PAUSE = 900L\nfun poll() {\n  Thread.sleep(PAUSE)\n}\n')).toEqual([
      'PAUSE',
    ]);
    expect(kotlin('fun poll() { Thread.sleep(PAUSE) }\nconst val PAUSE = 900L\n')).toEqual([
      'PAUSE',
    ]);
  });

  it('ignores a duration of a value it does not know', () => {
    expect(kotlin('const val PAUSE = other.seconds\nfun poll() {\n  delay(PAUSE)\n}\n')).toEqual(
      [],
    );
  });
});

describe('a delay name that a method declares for itself', () => {
  it('is not the constant', () => {
    expect(
      java('  public void poll() {\n    int PAUSE = read();\n    Thread.sleep(PAUSE);\n  }'),
    ).toEqual([]);
    expect(java('  public void poll() {\n    Thread.sleep(PAUSE);\n  }')).toEqual(['PAUSE']);
  });
});
