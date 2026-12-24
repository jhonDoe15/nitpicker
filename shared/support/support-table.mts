export type Outcome = 'refused' | 'skipped';

type CiJob = {
  readonly workflow: string;
  readonly job: string;
  readonly version: string;
};

export type Support = {
  readonly name: string;
  readonly preset: string;
  readonly floor: string;
  readonly below: Outcome;
  readonly effect: string;
  readonly detect: string;
  readonly ci?: CiJob;
  readonly untested?: string;
};

function floorJob(version: string): CiJob {
  return { workflow: 'platforms', job: 'floors', version };
}

export const SUPPORT = {
  node: {
    name: 'Node.js',
    preset: 'every',
    floor: '22.14',
    below: 'refused',
    effect: 'the run stops before any check',
    detect: 'the Node.js that started nitpicker',
    ci: floorJob('22.14.0'),
  },
  nodeForTypeScript7: {
    name: 'Node.js for a TypeScript 7 project',
    preset: 'TypeScript, JavaScript',
    floor: '22.19',
    below: 'refused',
    effect: 'the run stops; TypeScript 7 is read through the TypeScript 6 API nitpicker brings',
    detect: 'the Node.js that started nitpicker',
    ci: floorJob('22.19.0'),
  },
  typescript: {
    name: 'TypeScript',
    preset: 'TypeScript, JavaScript',
    floor: '5.0',
    below: 'refused',
    effect: 'the run stops before any check; below 5.7 it also needs Node.js 22.19',
    detect: "the project's installed typescript package",
    ci: floorJob('5.0.4'),
  },
  vitest: {
    name: 'Vitest',
    preset: 'TypeScript, JavaScript',
    floor: '3.2',
    below: 'refused',
    effect: 'the run stops before any check',
    detect: "the project's installed vitest package",
    ci: floorJob('3.2.0'),
  },
  jest: {
    name: 'Jest',
    preset: 'TypeScript, JavaScript',
    floor: '29',
    below: 'refused',
    effect: 'the run stops before any check',
    detect: "the project's installed jest package",
    ci: floorJob('29.0.0'),
  },
  mocha: {
    name: 'Mocha',
    preset: 'TypeScript, JavaScript',
    floor: '10',
    below: 'refused',
    effect: 'the run stops before any check',
    detect: "the project's installed mocha package",
    ci: floorJob('10.0.0'),
  },
  jdk: {
    name: 'JDK running the build',
    preset: 'Java, Kotlin',
    floor: '17',
    below: 'refused',
    effect: '`doctor` reports a problem; the helper tools built for Java 17 cannot start on it',
    detect: '`java -version` of JAVA_HOME or the PATH',
    ci: floorJob('17'),
  },
  jdkForErrorProne: {
    name: 'JDK for Error Prone, the formatters and Checkstyle 13',
    preset: 'Java, Kotlin',
    floor: '21',
    below: 'skipped',
    effect: 'those tools are skipped with a `tool-skipped` error',
    detect: 'the JDKs installed on the machine; a Gradle toolchain may provide another',
    ci: { workflow: 'platforms', job: 'samples', version: '21' },
  },
  gradle: {
    name: 'Gradle',
    preset: 'Java, Kotlin',
    floor: '7.5',
    below: 'refused',
    effect: 'the build stops and says which Gradle it needs',
    detect: 'the wrapper properties, or `gradle --version`',
    ci: floorJob('7.5.1'),
  },
  maven: {
    name: 'Maven',
    preset: 'Java, Kotlin',
    floor: '3.6.3',
    below: 'refused',
    effect: 'the build stops and says which Maven it needs',
    detect: 'the wrapper properties, or `mvn --version`',
    ci: floorJob('3.6.3'),
  },
  kotlin: {
    name: 'Kotlin',
    preset: 'Kotlin',
    floor: '1.9',
    below: 'skipped',
    effect: 'not tried; on 2.2 and older the compiler lint does not run (#5192)',
    detect: "the build's Kotlin Gradle plugin; `doctor` does not read it",
    untested: 'tried by hand on 1.9.25 to 2.2.21; a CI run waits for #5192',
  },
  rust: {
    name: 'Rust',
    preset: 'Rust',
    floor: '1.74',
    below: 'refused',
    effect: 'clippy ends with a tool error, because Cargo has no `--keep-going` there',
    detect: '`cargo --version` in the project folder, so `rust-toolchain.toml` picks it',
    ci: floorJob('1.74.0'),
  },
  python: {
    name: 'Python',
    preset: 'Python',
    floor: '3.10',
    below: 'skipped',
    effect: 'the AST rules, dependency checks, source fixes and mutation testing are skipped',
    detect: '`python --version` in the project environment',
    ci: { workflow: 'python-e2e', job: 'python-shard', version: '3.10' },
  },
  go: {
    name: 'Go',
    preset: 'Go',
    floor: '1.27',
    below: 'skipped',
    effect: 'Go downloads a 1.27 toolchain for the lint program, or the build fails',
    detect: '`go version`',
    untested: 'the Go preset is on hold',
  },
} as const satisfies Readonly<Record<string, Support>>;

export type SupportId = keyof typeof SUPPORT;
