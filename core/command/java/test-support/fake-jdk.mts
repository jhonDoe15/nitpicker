import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';

type FakeAnswer = {
  readonly status?: number;
  readonly stdout?: string;
  readonly stderr?: string;
};

type FakeJdkRun = {
  readonly tool: string;
  readonly args: readonly string[];
  readonly cwd: string;
};

type ToolContext = {
  readonly after: (name: string, offset?: number) => string;
  readonly cwd: string;
};

const FIRST_FINDING_LINE = 3;
export const GOOGLE_CHECKS = [
  '<module name="Checker">',
  '<module name="TreeWalker">',
  '<module name="MethodName"><property name="format" value="^[a-z]+$"/></module>',
  '<module name="IllegalTokenText"><property name="format" value="x"/></module>',
  '<module name="GoogleNonConstantFieldName"/>',
  '<module name="TodoComment"><property name="id" value="TodoFormat"/></module>',
  '</module>',
  '</module>',
].join('\n');

const DESIGN_FACTS = 'nitpicker.designfacts.DesignFacts';
const FILE_LIST_AFTER_MAIN = 3;

function lines(file: string): string[] {
  return statSync(file, { throwIfNoEntry: false })?.isFile()
    ? readFileSync(file, 'utf8').split(/\r?\n/u).filter(Boolean)
    : [];
}

function sarif(name: string, results: readonly unknown[]): string {
  return JSON.stringify({ version: '2.1.0', runs: [{ tool: { driver: { name } }, results }] });
}

function put(file: string, text: string): void {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
}

function readArgumentFile(argument: string): string[] {
  return readFileSync(argument.slice(1), 'utf8')
    .split(/\r?\n/u)
    .filter(Boolean)
    .map((token) => token.slice(1, -1).replaceAll(/\\(["\\])/gu, '$1'));
}

function designFacts({ after }: ToolContext): void {
  const modules = lines(after(DESIGN_FACTS, FILE_LIST_AFTER_MAIN)).map((file) => ({
    file,
    role: 'production',
  }));
  put(after(DESIGN_FACTS), JSON.stringify({ modules, types: [], callables: [] }));
}

function pmd({ after, cwd }: ToolContext): void {
  const source = path.join(cwd, 'src/main/java/demo/A.java');
  put(
    after('--report-file'),
    sarif(
      'PMD',
      lines(path.join(cwd, 'violations.txt')).map((text, index) => ({
        ruleId: 'UnusedPrivateField',
        message: { text },
        locations: [
          {
            physicalLocation: {
              artifactLocation: { uri: `file://${source}` },
              region: { startLine: index + FIRST_FINDING_LINE },
            },
          },
        ],
      })),
    ),
  );
}

function copyOrWrite(target: string, source: string, fallback: string): void {
  put(target, existsSync(source) ? readFileSync(source, 'utf8') : fallback);
}

const HANDLERS: Readonly<Record<string, (context: ToolContext) => void>> = {
  'net.sourceforge.pmd.cli.PmdCli': pmd,
  'edu.umd.cs.findbugs.FindBugs2'({ after }) {
    put(after('-output'), sarif('SpotBugs', []));
  },
  'com.puppycrawl.tools.checkstyle.Main'({ after }) {
    put(after('-o'), '<checkstyle version="13.5.0"></checkstyle>');
  },
  'org.jacoco.cli.internal.Main'({ after, cwd }) {
    copyOrWrite(after('--xml'), path.join(cwd, 'jacoco.xml'), '<report name="demo"></report>');
  },
  'org.pitest.mutationtest.commandline.MutationCoverageReport'({ after, cwd }) {
    copyOrWrite(
      path.join(after('--reportDir'), 'mutations.xml'),
      path.join(cwd, 'mutations.xml'),
      '<mutations/>',
    );
  },
  'com.google.googlejavaformat.java.Main'() {},
  'de.thetaphi.forbiddenapis.cli.CliMain'() {},
  [DESIGN_FACTS]: designFacts,
};

const PROGRAMS: ReadonlySet<string> = new Set([
  'StructureMetrics',
  'nitpicker.errorprone.ErrorProneReport',
  'CpdReport',
]);

function java({ args, cwd }: Omit<FakeJdkRun, 'tool'>): FakeAnswer {
  const tokens = args[0]?.startsWith('@') ? readArgumentFile(args[0]) : args;
  function after(name: string, offset = 1): string {
    return tokens[tokens.indexOf(name) + offset] ?? '';
  }
  const mainClass = tokens.find((token) => /^[a-z]\w*(?:\.[\w$]+)+$/u.test(token));
  const program = tokens.find((token) => PROGRAMS.has(token));
  if (args[0] === '-version') {
    return { stderr: 'openjdk version "21.0.1" 2023-10-17\n' };
  }
  if (args[0] === '-XshowSettings:properties') {
    return { stderr: '    java.vendor = Fake\n    java.version = 21.0.1\n' };
  }
  if (program === 'StructureMetrics') {
    put(after(program), '[]');
    put(after(program, 2), '{"files":{},"classes":[]}');
  } else if (program === 'nitpicker.errorprone.ErrorProneReport') {
    put(after(program), '[]\n');
  } else if (program === 'GeneratedClasses') {
    put(after(program), '');
  } else if (program === 'CpdReport') {
    copyOrWrite(after(program), path.join(cwd, 'cpd.xml'), '<pmd-cpd/>');
  } else {
    const handler = mainClass === undefined ? undefined : HANDLERS[mainClass];
    if (handler === undefined) {
      throw new Error(`fake java does not know how to run: ${tokens.join(' ')}`);
    }
    handler({ after, cwd });
  }
  return {};
}

function jdeps({ args, cwd }: Omit<FakeJdkRun, 'tool'>): FakeAnswer {
  const testClasses = args.some((argument) => argument.includes('test-classes'));
  const reports = ['jdeps.txt', 'jdeps/jdeps.txt', ...(testClasses ? ['jdeps/jdeps-test.txt'] : [])]
    .map((file) => path.join(cwd, file))
    .filter((file) => existsSync(file));
  return { stdout: reports.map((file) => readFileSync(file, 'utf8')).join('') };
}

function javac({ args }: { readonly args: readonly string[] }): FakeAnswer {
  return args[0] === '-version' ? { stdout: 'javac 21.0.1\n' } : {};
}

const TOOLS: Readonly<Record<string, (run: Omit<FakeJdkRun, 'tool'>) => FakeAnswer>> = {
  java,
  javac,
  jdeps,
};

export const fakeJdkTools: readonly string[] = Object.keys(TOOLS);

export function runFakeJdk({ tool, args, cwd }: FakeJdkRun): Required<FakeAnswer> {
  return { status: 0, stdout: '', stderr: '', ...TOOLS[tool]?.({ args, cwd }) };
}
