import { describe, expect, it } from 'vitest';
import {
  file,
  fn,
  importOf,
  klass,
  parameter,
  type Loose,
} from '../../../test-support/loose-facts.mts';
import { findingFactory } from '../../../finding/review-finding.mts';
import { springFindings } from '../../test-support/spring-test-facts.mts';

const IMPORTS = [
  'org.springframework.context.annotation.Configuration',
  'org.springframework.context.annotation.Bean',
  'org.springframework.scheduling.annotation.Scheduled',
  'org.springframework.scheduling.annotation.Async',
].map((path) => importOf(path));

function annotation(name: string, ...names: string[]): Loose {
  return { name, type: name, arguments: names.map((key) => ({ name: key, text: '5' })) };
}

function linesOf(rule: string, own: Loose, above: Loose): number[] {
  const shared = { imports: IMPORTS, scopes: [], catches: [], literals: [], locals: [] };
  const empty = { nullReturns: [], exceptionUses: [], throws: [], invocations: [] };
  const files = [
    file({ ...shared, ...empty, path: 'Ledger.kt', ...own }),
    file({ ...shared, ...empty, path: 'Base.kt', ...above }),
  ];
  return springFindings(files, {
    finding: findingFactory(),
    manifest: { spring: true },
    projectFiles: files,
    projectRoot: '/missing',
    javaRoots: [],
  })
    .filter((found) => found.rule === rule)
    .map(({ location }) => location.line);
}

describe('SpringLiteConfiguration with inherited bean methods', () => {
  const ledger = klass('Ledger', {
    line: 3,
    supers: ['Base'],
    annotations: [annotation('Configuration')],
  });

  function reported(bean: Loose, own: Loose[] = []): number[] {
    return linesOf(
      'SpringLiteConfiguration',
      { classes: [ledger], functions: own },
      {
        classes: [klass('Base'), klass('Wired', { annotations: [annotation('Bean')] })],
        functions: [bean],
      },
    );
  }

  it.each(['Bean', 'Wired'])('reports a class whose superclass has a @%s method', (name) => {
    const entries = [{ name, arguments: [] }];
    const bean = fn('build', { owner: 'Base', annotationEntries: entries });

    expect(reported(bean)).toEqual([3]);
  });

  it.each([{ modifiers: ['abstract'] }, { visibility: 'private' }, { annotationEntries: [] }])(
    'skips a method above with %o',
    (change) => {
      const bean = { owner: 'Base', annotationEntries: [annotation('Bean')], ...change };

      expect(reported(fn('build', bean))).toEqual([]);
    },
  );

  it('reports a bean method that the class only overloads', () => {
    const bean = fn('build', { owner: 'Base', annotationEntries: [annotation('Bean')] });
    const overload = fn('build', { owner: 'Ledger', parameters: [parameter('size', 'Int')] });

    expect(reported(bean, [overload])).toEqual([3]);
  });

  it('skips a bean method that the class declares again without the annotation', () => {
    const bean = fn('build', { owner: 'Base', annotationEntries: [annotation('Bean')] });

    expect(reported(bean, [fn('build', { owner: 'Ledger' })])).toEqual([]);
  });
});

describe('SpringScheduledFixedDelay with inherited @Async', () => {
  const functions = [
    fn('poll', {
      owner: 'Ledger',
      line: 7,
      annotationEntries: [annotation('Scheduled', 'fixedRate')],
    }),
  ];
  const own = { classes: [klass('Ledger', { supers: ['Base'] })], functions };

  it.each([
    ['the class above', { classes: [klass('Base', { annotations: [annotation('Async')] })] }],
    [
      'the method above',
      {
        classes: [klass('Base')],
        functions: [fn('poll', { owner: 'Base', annotationEntries: [annotation('Async')] })],
      },
    ],
  ])('reports a fixed rate when %s is @Async', (_, above) => {
    expect(linesOf('SpringScheduledFixedDelay', own, above)).toEqual([7]);
  });

  it.each([
    ['push', 'public'],
    ['poll', 'private'],
  ])('skips a fixed rate when %s above is @Async and %s', (name, visibility) => {
    const async = { owner: 'Base', visibility, annotationEntries: [annotation('Async')] };
    const other = fn(name, async);

    expect(
      linesOf('SpringScheduledFixedDelay', own, { classes: [klass('Base')], functions: [other] }),
    ).toEqual([]);
  });

  it('reports a fixed rate on a method that is @Async itself, written without its type', () => {
    const async = { name: 'Async', arguments: [] };
    const poll = fn('poll', {
      owner: 'Ledger',
      line: 7,
      annotationEntries: [annotation('Scheduled', 'fixedRate'), async],
    });
    const ledger = klass('Ledger', { supers: ['Missing'] });

    expect(
      linesOf('SpringScheduledFixedDelay', { classes: [ledger], functions: [poll] }, {}),
    ).toEqual([7]);
  });

  it('skips a fixed rate when no class above is @Async or known', () => {
    const ledger = klass('Ledger', { supers: ['Missing', 'Base'] });
    const base = klass('Base', { supers: ['Ledger'] });

    expect(
      linesOf('SpringScheduledFixedDelay', { classes: [ledger], functions }, { classes: [base] }),
    ).toEqual([]);
  });
});
