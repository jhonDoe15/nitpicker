import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

interface Entry {
  bodies: string[];
  libraries: { module: string; function: string }[];
}

const CATALOGUE = new URL('../../../engine/src/stated/provided/catalogue.json', import.meta.url);
const CENTRAL = 'https://repo1.maven.org/maven2';
const JARS = {
  'commons-lang3.jar': 'org/apache/commons/commons-lang3/3.18.0/commons-lang3-3.18.0.jar',
  'commons-lang3-old.jar': 'org/apache/commons/commons-lang3/3.0/commons-lang3-3.0.jar',
  'spring-core.jar': 'org/springframework/spring-core/6.2.8/spring-core-6.2.8.jar',
  'spring-core-old.jar':
    'org/springframework/spring-core/4.3.30.RELEASE/spring-core-4.3.30.RELEASE.jar',
};
const CLASS_PATHS = [
  ['commons-lang3.jar', 'spring-core.jar'],
  ['commons-lang3-old.jar', 'spring-core-old.jar'],
];

const { java } = JSON.parse(readFileSync(CATALOGUE, 'utf8')) as { java: Entry[] };
const checks = java.flatMap((entry) =>
  entry.bodies.flatMap((body) =>
    entry.libraries.map((library) => {
      const call = `${library.module}.${library.function}`;
      return `check(${JSON.stringify(`${body} = ${call}`)}, text -> ${body}, text -> ${call}(text));`;
    }),
  ),
);

const PROGRAM = `
import java.util.function.Predicate;

class Bodies {
  static int failures = 0;

  static void check(String name, Predicate<String> written, Predicate<String> provided) {
    int inputs = 0;
    int differences = compare(null, written, provided) + compare("", written, provided);
    for (int point = 0; point <= Character.MAX_CODE_POINT; point++) {
      String one = Character.toString(point);
      for (String text : new String[] {one, one + one, " " + one, one + "a"}) {
        inputs++;
        differences += compare(text, written, provided);
      }
    }
    failures += differences;
    System.out.println(name + ": " + (inputs + 2) + " inputs, " + differences + " differences");
  }

  static int compare(String text, Predicate<String> written, Predicate<String> provided) {
    return written.test(text) == provided.test(text) ? 0 : 1;
  }

  public static void main(String[] arguments) {
    ${checks.join('\n    ')}
    System.exit(failures == 0 ? 0 : 1);
  }
}
`;

const [kept] = process.argv.slice(2);
const folder = kept ? path.resolve(kept) : mkdtempSync(path.join(tmpdir(), 'java-bodies-'));
mkdirSync(folder, { recursive: true });
try {
  for (const [name, address] of Object.entries(JARS)) {
    const jar = path.join(folder, name);
    if (!existsSync(jar)) {
      execFileSync('curl', ['-sSfL', '--retry', '3', '-o', jar, `${CENTRAL}/${address}`]);
    }
  }
  writeFileSync(path.join(folder, 'Bodies.java'), PROGRAM);
  for (const jars of CLASS_PATHS) {
    const classPath = jars.map((jar) => path.join(folder, jar)).join(path.delimiter);
    console.log(jars.join(', '));
    execFileSync('java', ['-cp', classPath, path.join(folder, 'Bodies.java')], {
      stdio: 'inherit',
    });
  }
} finally {
  if (!kept) {
    rmSync(folder, { recursive: true, force: true });
  }
}
