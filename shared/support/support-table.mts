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
    untested: 'no TypeScript 7 sample yet',
  },
  typescript: {
    name: 'TypeScript',
    preset: 'TypeScript, JavaScript',
    floor: '5.7',
    below: 'refused',
    effect: 'the run stops before any check',
    detect: "the project's installed typescript package",
    untested: 'no floor sample yet',
  },
  vitest: {
    name: 'Vitest',
    preset: 'TypeScript, JavaScript',
    floor: '3.2',
    below: 'refused',
    effect: 'the run stops before any check',
    detect: "the project's installed vitest package",
    untested: 'no floor sample yet',
  },
  jest: {
    name: 'Jest',
    preset: 'TypeScript, JavaScript',
    floor: '29',
    below: 'refused',
    effect: 'the run stops before any check',
    detect: "the project's installed jest package",
    untested: 'no floor sample yet',
  },
  mocha: {
    name: 'Mocha',
    preset: 'TypeScript, JavaScript',
    floor: '10',
    below: 'refused',
    effect: 'the run stops before any check',
    detect: "the project's installed mocha package",
    untested: 'no floor sample yet',
  },
  jdk: {
    name: 'JDK running the build',
    preset: 'Java, Kotlin',
    floor: '17',
    below: 'refused',
    effect: 'the tools nitpicker runs on the JDK cannot start',
    detect: '`java -version` of JAVA_HOME or the PATH',
    untested: 'no floor sample yet',
  },
  jdkForErrorProne: {
    name: 'JDK for Error Prone, the formatters and Checkstyle 13',
    preset: 'Java, Kotlin',
    floor: '21',
    below: 'skipped',
    effect: 'those tools are skipped with a `tool-skipped` error',
    detect: '`java -version` of JAVA_HOME or the PATH',
    untested: 'the samples run on JDK 21, which is the floor',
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
    untested: 'no floor sample yet',
  },
  python: {
    name: 'Python',
    preset: 'Python',
    floor: '3.10',
    below: 'skipped',
    effect: 'the AST rules, dependency checks and mutation testing are skipped with a note',
    detect: '`python --version` in the project environment',
    untested: 'no floor sample yet',
  },
  go: {
    name: 'Go',
    preset: 'Go',
    floor: '1.26',
    below: 'skipped',
    effect: 'Go downloads a newer toolchain to build the formatters, or the build fails',
    detect: '`go version`',
    untested: 'the Go preset is on hold',
  },
} as const satisfies Readonly<Record<string, Support>>;

export type SupportId = keyof typeof SUPPORT;
