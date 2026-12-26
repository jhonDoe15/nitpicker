import { readFileSync } from 'node:fs';
import path from 'node:path';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import { pathInside, projectSourceFiles, sourceRootsOf, testFilesUnder } from '../java-sources.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import type { SourceProject } from '../review-types.mts';
import { testClassOf, type TestClass } from './test-class.mts';

export const SPRING_CONTEXT_RULE = 'SpringContextPerMockSet';
export const SPRING_CONTEXT_EXCEPTION_RULE = `pmd/${SPRING_CONTEXT_RULE}`;
const MIN_CONTEXTS = 3;
const JAVA_EXTENSION = '.java';
const JAVA_EXTENSIONS = [JAVA_EXTENSION];
const BOOT_TEST = /^@SpringBootTest\b/u;
const BOOT_TEST_USE = /@SpringBootTest\b/u;
const EXPLICIT_CLASSES = /^@(?:SpringBootTest\(.*\bclasses=|ContextConfiguration\b)/u;
const LOCAL_CONFIGURATION = /@SpringBoot(?:Application|Configuration)\b/u;
const WORTH_READING = /@SpringBootTest\b|\bextends\b|\babstract\b/u;
const EXTENDED = /\bextends\s+(?:\w+\.)*(\w+)/gu;
const APPLICATION = /@SpringBootApplication\b/u;
const OUTSIDE_CONTEXT = new RegExp(
  [
    '^@(?:Slf4j|Log4j2|CommonsLog|DisplayName|DisplayNameGeneration|Tags?|TestMethodOrder|TestClassOrder',
    '|TestInstance|FixMethodOrder|Order|Timeout|Execution|SuppressWarnings|Deprecated|Transactional|Rollback',
    '|Commit|Sql|SqlGroup|SqlConfig)\\b',
    '|^@RunWith\\(Spring(?:JUnit4Class)?Runner\\.class\\)$',
    '|^@ExtendWith\\(\\{?(?:SpringExtension|MockitoExtension)\\.class\\}?\\)$',
  ].join(''),
  'u',
);
const REBUILT = /^@(?:DirtiesContext|Disabled|Ignore)\b/u;

type Located = TestClass & { readonly file: string };
type Context = { readonly mocks: string; readonly classes: readonly Located[] };

function springContextMessage({
  contexts,
  sharing,
  alike = 0,
  example,
  mocks,
}: {
  contexts: number;
  sharing: number;
  alike?: number;
  example: string;
  mocks: readonly string[];
}): string {
  const own = mocks.length === 0 ? 'no mock beans' : `the mock beans ${mocks.join(', ')}`;
  const starts =
    alike === 0
      ? 'This test class starts its own application context.'
      : `This test class and ${String(alike)} more with the same mock beans start an application context of their own.`;
  return `${starts} Its configuration is the same as that of ${String(sharing)} other test classes of the module (${example} is one) except for its mock beans (${own}), and every distinct set of @MockBean, @MockitoBean, @SpyBean and @MockitoSpyBean fields is a separate entry in Spring's context cache, so these classes start ${String(contexts)} contexts between them. Declare the mocks in a base class or @TestConfiguration that all of them share, or test this class without the whole context: a slice such as @WebMvcTest or a unit test that creates the class with new.`;
}

export const SPRING_CONTEXT_ALLOWED = springContextMessage({
  contexts: 3,
  sharing: 4,
  example: '<TestClass>',
  mocks: ['@MockBean <Type>'],
});

function chainOf(
  first: Located,
  byName: ReadonlyMap<string, Located>,
): readonly Located[] | undefined {
  const chain = [first];
  const seen = new Set([first.name]);
  for (const current of chain) {
    if (current.parent === undefined) {
      return chain;
    }
    const parent = byName.get(current.parent);
    if (parent === undefined || seen.has(parent.name)) {
      return undefined;
    }
    seen.add(parent.name);
    chain.push(parent);
  }
  return chain;
}

function configurationOf(chain: readonly Located[], localConfiguration: boolean): string {
  const annotations = chain.flatMap(({ annotations: written }) => written);
  const own = chain.filter(({ ownContext }) => ownContext).map(({ name }) => `own:${name}`);
  const searched =
    localConfiguration && !annotations.some((text) => EXPLICIT_CLASSES.test(text))
      ? chain.slice(0, 1).map(({ packageName }) => `package:${packageName}`)
      : [];
  const written = annotations.filter((text) => !OUTSIDE_CONTEXT.test(text));
  return [...new Set(written), ...own, ...searched].toSorted().join('\n');
}

function usableChain(
  found: Located,
  { byName, ambiguous }: { byName: Map<string, Located>; ambiguous: ReadonlySet<string> },
): readonly Located[] | undefined {
  const chain = chainOf(found, byName);
  if (chain === undefined || chain.some(({ name }) => ambiguous.has(name))) {
    return undefined;
  }
  const annotations = chain.flatMap(({ annotations: written }) => written);
  const booted = annotations.some((text) => BOOT_TEST.test(text));
  return booted && !annotations.some((text) => REBUILT.test(text)) ? chain : undefined;
}

type Configurations = Map<string, Map<string, Located[]>>;

function addContext(
  configurations: Configurations,
  { chain, found }: { chain: readonly Located[]; found: Located },
  localConfiguration: boolean,
): void {
  const configuration = configurationOf(chain, localConfiguration);
  const mocks = [...new Set(chain.flatMap((item) => item.mocks))].toSorted().join(', ');
  const contexts = configurations.get(configuration) ?? new Map<string, Located[]>();
  const sharing = contexts.get(mocks) ?? [];
  contexts.set(mocks, sharing);
  sharing.push(found);
  configurations.set(configuration, contexts);
}

function contextsOf(classes: readonly Located[], localConfiguration: boolean): Context[][] {
  const byName = new Map(classes.map((found) => [found.name, found]));
  const ambiguous = new Set(
    classes.filter((found) => byName.get(found.name) !== found).map(({ name }) => name),
  );
  const configurations: Configurations = new Map();
  for (const found of classes.filter((item) => !item.abstract && item.tests)) {
    const chain = usableChain(found, { byName, ambiguous });
    if (chain !== undefined) {
      addContext(configurations, { chain, found }, localConfiguration);
    }
  }
  return [...configurations.values()].map((contexts) =>
    [...contexts].map(([mocks, sharing]) => ({ mocks, classes: sharing })),
  );
}

function fileOf(context: Context): string {
  return context.classes[0]?.file ?? '';
}

function extraContexts(contexts: readonly Context[]): { extra: Context; largest: Context }[] {
  const bySize = contexts.toSorted(
    (left, right) =>
      right.classes.length - left.classes.length || left.mocks.localeCompare(right.mocks),
  );
  const [largest, ...others] = bySize;
  return largest === undefined || contexts.length < MIN_CONTEXTS
    ? []
    : others
        .map((extra) => ({ extra, largest }))
        .toSorted((left, right) => fileOf(left.extra).localeCompare(fileOf(right.extra)));
}

function moduleFindings(
  classes: readonly Located[],
  localConfiguration: boolean,
  finding: ReturnType<typeof findingFactory>,
): ReviewFinding[] {
  return contextsOf(classes, localConfiguration)
    .flatMap((contexts) => {
      const sharing = contexts.reduce((count, context) => count + context.classes.length, 0) - 1;
      return extraContexts(contexts).map((found) => ({ ...found, contexts, sharing }));
    })
    .flatMap(({ extra, largest, contexts, sharing }) => {
      const [reported] = extra.classes;
      const [example] = largest.classes;
      if (reported === undefined || example === undefined) {
        return [];
      }
      return [
        {
          ...finding({
            rule: SPRING_CONTEXT_RULE,
            file: reported.file,
            line: reported.line,
            symbol: reported.name,
            key: reported.name,
            message: springContextMessage({
              contexts: contexts.length,
              sharing,
              alike: extra.classes.length - 1,
              example: example.name,
              mocks: extra.mocks === '' ? [] : extra.mocks.split(', '),
            }),
          }),
          classification: 'descriptive',
        },
      ];
    });
}

function severalApplications(projectRoot: string, project: SourceProject): boolean {
  const applications = [
    ...projectSourceFiles(projectRoot, { projects: [project], kotlin: false, test: false }).keys(),
  ].filter((file) => APPLICATION.test(readFileSync(pathInside(projectRoot, file), 'utf8')));
  return applications.length > 1;
}

function projectFindings(
  projectRoot: string,
  { files, project }: { files: readonly string[]; project: SourceProject },
  finding: ReturnType<typeof findingFactory>,
): ReviewFinding[] {
  const texts = files.map((file) => ({
    file,
    text: readFileSync(pathInside(projectRoot, file), 'utf8'),
  }));
  if (!texts.some(({ text }) => BOOT_TEST_USE.test(text))) {
    return [];
  }
  const parents = new Set(
    texts.flatMap(({ text }) => [...text.matchAll(EXTENDED)].map((match) => match[1])),
  );
  const classes = texts
    .filter(
      ({ file, text }) =>
        WORTH_READING.test(text) || parents.has(path.basename(file, JAVA_EXTENSION)),
    )
    .flatMap(({ file, text }): Located[] => {
      const found = testClassOf(text);
      return found === undefined ? [] : [{ ...found, file }];
    });
  const localConfiguration = texts.some(({ text }) => LOCAL_CONFIGURATION.test(text));
  const findings = moduleFindings(classes, localConfiguration, finding);
  return findings.length > 0 && !localConfiguration && severalApplications(projectRoot, project)
    ? moduleFindings(classes, true, finding)
    : findings;
}

export function readSpringContextFindings(
  projectRoot: string,
  {
    projects,
    policy = {},
  }: {
    projects: readonly SourceProject[];
    policy?: { readonly exclude?: readonly string[] | undefined };
  },
): ReviewFinding[] {
  const finding = findingFactory();
  const seen = new Set<string>();
  return projects.flatMap((project) => {
    const roots = sourceRootsOf(project, { kotlin: false, test: true });
    const files = testFilesUnder(projectRoot, roots, {
      extensions: JAVA_EXTENSIONS,
      exclude: policy.exclude ?? [],
    }).filter((file) => !seen.has(file));
    for (const file of files) {
      seen.add(file);
    }
    return projectFindings(projectRoot, { files, project }, finding);
  });
}
