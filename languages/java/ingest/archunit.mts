import {
  createIdentityCounter,
  testCaseProblem,
  childrenNamed,
  parseXml,
  type XmlElement,
} from '../../../shared/ingest/report-records.mts';
import { textOf } from '../../../shared/values/readers.mts';

const problemOf: (testCase: XmlElement) => { problem: XmlElement } | undefined = testCaseProblem;

type ArchunitOptions = {
  readonly tool?: string;
  readonly resolvePath?: (className: string, fileName: string | undefined) => string | undefined;
  readonly publicUser?: PublicUser;
};

export type PublicUser = (className: string) => string | undefined;

type Context = {
  readonly tool: string;
  readonly resolvePath: (className: string, fileName: string | undefined) => string | undefined;
  readonly unique: (identity: string) => string;
  readonly publicUser: PublicUser;
};

type Report = Context & {
  readonly rule: string;
  readonly stated: string;
  readonly testClass: string;
  readonly testPath: string | undefined;
};

type Violation = {
  count: number;
  sample: string;
  fileName: string | undefined;
  line: number | undefined;
};

type ArchunitFinding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly identity: string;
  readonly message: string;
  readonly classification: 'enforceable';
  readonly symbol?: string;
  readonly location?: { readonly line: number };
};

const VIOLATION = /^([A-Z][A-Za-z ]*?) <((?:[^<>]|<\w+>)+)>/;
const SOURCE_REFERENCE = /\s+in \(([^():]+\.(?:java|kt|groovy)):(\d+)\)\s*$/;
const RULE_TEXT = /Rule '([\s\S]+?)' was violated \(/;
const TARGET =
  /> (?:calls (?:method|constructor)|(?:gets|sets|accesses) (?:static )?field) <([\w$.]+)\.[\w$<>]+[(>]/;
const ACCESS_RULE = /\b(?:packages?|layers?|slices?|modules?|internal)\b/iu;
const MEMBER_KINDS = new Set(['Method', 'Field', 'Lambda']);

export function ingestArchunit(
  xml: string,
  options: ArchunitOptions = {},
): { findings: ArchunitFinding[] } {
  const root = parseXml(xml);
  const suites = root.name === 'testsuites' ? childrenNamed(root, 'testsuite') : [root];
  if (suites.some((suite) => suite.name !== 'testsuite')) {
    throw new TypeError('ArchUnit JUnit report root element must be <testsuite>');
  }
  const context: Context = {
    tool: options.tool ?? 'archunit',
    resolvePath: options.resolvePath ?? (() => undefined),
    unique: createIdentityCounter(),
    publicUser: options.publicUser ?? (() => undefined),
  };
  return {
    findings: suites.flatMap((suite) =>
      childrenNamed(suite, 'testcase').flatMap((testCase) =>
        testCaseFindings({ suite, testCase }, context),
      ),
    ),
  };
}

function statedRule(failureText: string): string {
  return (RULE_TEXT.exec(failureText)?.[1] ?? '').replaceAll(/\s+/g, ' ');
}

function testCaseFindings(
  { suite, testCase }: { suite: XmlElement; testCase: XmlElement },
  context: Context,
): ArchunitFinding[] {
  const failure = problemOf(testCase)?.problem;
  if (failure === undefined) {
    return [];
  }
  const rule = testCase.attrs['name'] || 'archunit';
  const testClass = testCase.attrs['classname'] ?? suite.attrs['name'] ?? '';
  const testPath = context.resolvePath(testClass, undefined);
  const failureText = failure.attrs['message'] ?? '';
  const violations = parseViolations(failureText);
  const stated = statedRule(failureText);
  const report: Report = { ...context, rule, stated, testClass, testPath };
  if (violations.size === 0) {
    return missingViolationFindings(report);
  }
  return [...violations].flatMap(([className, violation]) =>
    violationFinding(className, violation, report),
  );
}

function missingViolationFindings({
  tool,
  rule,
  testClass,
  testPath,
  unique,
}: Report): ArchunitFinding[] {
  return testPath === undefined
    ? []
    : [
        {
          tool,
          rule,
          path: testPath,
          identity: unique(`${testClass}:test-failure`),
          message: `ArchUnit rule ${rule} failed without reporting violations`,
          classification: 'enforceable',
        },
      ];
}

function violationFinding(
  className: string,
  { count, sample, fileName, line }: Violation,
  { tool, rule, stated, testPath, resolvePath, unique, publicUser }: Report,
): ArchunitFinding[] {
  const ownPath = resolvePath(className, fileName);
  const filePath = ownPath ?? testPath;
  return filePath === undefined
    ? []
    : [
        {
          tool,
          rule,
          path: filePath,
          identity: unique(className),
          message: [
            `ArchUnit rule ${rule} violated by ${className}`,
            ` (${String(count)} violation${count === 1 ? '' : 's'}): ${sample}`,
            statedText(stated),
            alternative({ className, sample, stated }, publicUser),
          ].join(''),
          classification: 'enforceable',
          symbol: className,
          ...(ownPath === undefined || line === undefined ? {} : { location: { line } }),
        },
      ];
}

function statedText(stated: string): string {
  return stated === '' ? '' : `. The rule: ${stated.replace(/\.$/u, '')}`;
}

type Offence = { readonly className: string; readonly sample: string; readonly stated: string };

function isOutside(className: string, target: string): boolean {
  const [, , ...reversed] = target.split('.').toReversed();
  const above = reversed.toReversed().join('.');
  return above !== '' && !className.startsWith(`${above}.`);
}

function alternative({ className, sample, stated }: Offence, publicUser: PublicUser): string {
  const target = TARGET.exec(sample)?.[1];
  if (target === undefined || !ACCESS_RULE.test(stated) || !isOutside(className, target)) {
    return '';
  }
  const user = publicUser(target);
  return user === undefined
    ? ''
    : `. ${user} already uses ${target.slice(target.lastIndexOf('.') + 1)}: look there for a public method to call instead`;
}

function parseViolations(message: string): Map<string, Violation> {
  const violations = new Map<string, Violation>();
  for (const rawLine of message.split(/\r?\n/)) {
    const line = rawLine.trim();
    const match = VIOLATION.exec(line);
    if (match === null) {
      continue;
    }
    const className = ownerClass(textOf(match[1]), textOf(match[2]));
    if (className === undefined) {
      continue;
    }
    const reference = SOURCE_REFERENCE.exec(line);
    const entry: Violation = violations.get(className) ?? {
      count: 0,
      sample: line.replace(SOURCE_REFERENCE, ''),
      fileName: undefined,
      line: lineIn(reference?.[2]),
    };
    entry.count += 1;
    entry.fileName ??= reference?.[1];
    violations.set(className, entry);
  }
  return violations;
}

function lineIn(text: string | undefined): number | undefined {
  const line = Number(text ?? 0);
  return line > 0 ? line : undefined;
}

function ownerClass(kind: string, subject: string): string | undefined {
  const name = textOf(subject.split('(')[0]).replace(/\.<(?:cl)?init>$/, '');
  const owner = MEMBER_KINDS.has(kind) ? name.slice(0, Math.max(0, name.lastIndexOf('.'))) : name;
  return /^[\w$.]+$/.test(owner) ? owner : undefined;
}
