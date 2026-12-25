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

const WEB = 'org.springframework.web.bind.annotation';
const IMPORTS = [
  importOf(WEB, { all: true }),
  importOf('jakarta.validation.constraints', { all: true }),
  importOf('jakarta.validation.Valid'),
  importOf('org.springframework.http', { all: true }),
  importOf('org.springframework.web.servlet.view.RedirectView'),
  importOf('org.springframework.security.core.userdetails.User'),
  importOf('org.springframework.beans.factory.ObjectProvider'),
];

const annotation = (name: string, args: Loose[] = []): Loose => ({
  name,
  type: name,
  arguments: args,
});
const given = (text: string, name?: string): Loose => ({ text, name });
const API = { id: 1, k: 'class', qualified: 'Api', line: 1 };
const HANDLE = { id: 2, k: 'fun', name: 'handle', line: 3, parent: 1 };

function found(rule: string, overrides: Loose): string[] {
  const files = [
    file({
      imports: IMPORTS,
      classes: [klass('Api')],
      functions: [
        fn('handle', {
          owner: 'Api',
          line: 3,
          annotationEntries: [annotation('ExceptionHandler'), annotation('PostMapping')],
          parameters: [parameter('failure', 'Exception'), parameter('url', 'String')],
        }),
      ],
      scopes: [API, HANDLE],
      invocations: [],
      locals: [],
      returnValues: [],
      properties: [],
      catches: [],
      literals: [],
      nullReturns: [],
      exceptionUses: [],
      throws: [],
      ...overrides,
    }),
  ];
  return springFindings(files, {
    finding: findingFactory(),
    manifest: { spring: true },
    projectFiles: files,
    projectRoot: '/nonexistent',
    javaRoots: [],
  })
    .filter((finding) => finding.rule === rule)
    .map((finding) => `${finding.symbol} ${String(finding.location.line)}`);
}

describe('exception text that a handler returns', () => {
  const use = (overrides: Loose): Loose => ({
    scope: 2,
    line: 4,
    name: 'failure',
    path: [],
    calls: [{}],
    parameter: true,
    ...overrides,
  });

  it('reports the message of a cause', () => {
    const exceptionUses = [use({ path: ['cause', 'message'], context: 'concat' })];

    expect(found('SpringNoErrorLeak', { exceptionUses })).toEqual(['Api.handle.failure 4']);
  });

  it.each([
    { context: 'concat', reported: ['Api.handle.failure 4'] },
    { context: 'other', reported: [] },
  ])('judges a $context use', ({ context, reported }) => {
    const exceptionUses = [use({ context })];

    expect(found('SpringNoErrorLeak', { exceptionUses })).toEqual(reported);
  });
});

describe('redirects that a request names', () => {
  const read = (overrides: Loose = {}): Loose => ({
    name: 'url',
    prefixes: ['redirect:'],
    ...overrides,
  });
  const invocation = (name: string, overrides: Loose = {}): Loose => ({
    name,
    scope: 2,
    line: 6,
    arguments: [{ text: 'url', reads: [{ name: 'url' }] }],
    ...overrides,
  });

  it('reports one finding for two redirects on a line', () => {
    const returnValues = [{ scope: 2, line: 6, reads: [read()] }];
    const invocations = [invocation('go', { arguments: [{ text: 'x', reads: [read()] }] })];

    expect(found('SpringOpenRedirect', { returnValues, invocations })).toEqual(['Api.handle 6']);
  });

  it('takes no redirect from a value without a prefix', () => {
    const returnValues = [
      { scope: 2, line: 6, reads: [{ name: 'url' }] },
      { scope: 2, line: 7 },
    ];

    expect(found('SpringOpenRedirect', { returnValues })).toEqual([]);
  });

  it.each([
    { title: 'a RedirectView by position', call: invocation('RedirectView'), reported: true },
    {
      title: 'a created response of no receiver',
      call: invocation('location'),
      reported: false,
    },
    {
      title: 'a Location header',
      call: invocation('header', {
        arguments: [{ text: '"Location"' }, { text: 'url', reads: [{ name: 'url' }] }],
      }),
      reported: true,
    },
  ])('judges $title', ({ call, reported }) => {
    expect(found('SpringOpenRedirect', { invocations: [call] }).length === 1).toBe(reported);
  });
});

describe('facts that leave a list out', () => {
  it('finds no redirect without returned values', () => {
    expect(found('SpringOpenRedirect', { returnValues: undefined, locals: undefined })).toEqual([]);
  });

  it('reads a function that records no annotations', () => {
    const plain = fn('plain', {
      owner: 'Api',
      line: 20,
      annotations: undefined,
      annotationEntries: undefined,
    });

    expect(found('SpringCorsWildcard', { functions: [plain] })).toEqual([]);
  });

  it.each([
    { name: 'requestMatchers', reported: true },
    { name: 'httpBasic', reported: false },
  ])('judges ignoring().$name of every path', ({ name, reported }) => {
    const invocations = [
      { scope: 2, line: 12, name, previous: { name: 'ignoring' }, arguments: [given('"/**"')] },
    ];

    expect(found('SpringPermitAllAnyRequest', { invocations }).length === 1).toBe(reported);
  });
});

describe('security settings read from partial facts', () => {
  const origins = [given('"*"'), given('"true"', 'allowCredentials')];

  it('reports credentials shared with every origin on a handler', () => {
    const functions = [
      fn('cors', {
        owner: 'Api',
        line: 9,
        annotationEntries: [annotation('CrossOrigin', origins)],
      }),
    ];
    expect(found('SpringCorsWildcard', { functions })).toEqual(['Api.cors 9']);
  });

  it.each([
    {
      rule: 'SpringPermitAllAnyRequest',
      call: { name: 'authorize', arguments: [given('anyRequest'), given('authenticated')] },
      reported: false,
    },
    {
      rule: 'SpringPermitAllAnyRequest',
      call: { name: 'authorize', arguments: [given('anyRequest')] },
      reported: false,
    },
    {
      rule: 'SpringPasswordEncoder',
      call: { name: 'withDefaultPasswordEncoder', receiver: 'Other', arguments: [] },
      reported: false,
    },
    {
      rule: 'SpringHardcodedUser',
      call: { name: 'password', receiver: 'User.builder()', arguments: [] },
      reported: false,
    },
    {
      rule: 'SpringHardcodedUser',
      call: { name: 'password', arguments: [given('"secret"')] },
      reported: false,
    },
  ])('judges $call.name for $rule', ({ rule, call, reported }) => {
    const invocations = [{ scope: 2, line: 12, ...call }];

    expect(found(rule, { invocations }).length === 1).toBe(reported);
  });
});

describe('ordered providers that nothing names', () => {
  it('ignores an iteration without a receiver or a range', () => {
    const invocations = [{ name: 'forEach', scope: 2, line: 14, arguments: [] }];
    const scopes = [API, HANDLE, { id: 4, k: 'foreach', condition: 'for', parent: 2, line: 15 }];

    expect(found('SpringOrderedProvider', { invocations, scopes })).toEqual([]);
  });
});

describe('constraints of a request body that records little', () => {
  const body = (name: string, members: Loose[], overrides: Loose = {}): Loose =>
    klass(name, { primaryParameters: members, ...overrides });
  const member = (type: string | undefined, entries?: Loose[]): Loose =>
    parameter('item', type, { property: 'val', annotationEntries: entries });
  const reported = (classes: Loose[], type: string | undefined): boolean =>
    found('SpringValidRequestBody', {
      classes: [klass('Api'), ...classes],
      functions: [
        fn('handle', {
          owner: 'Api',
          line: 3,
          annotationEntries: [annotation('PostMapping')],
          parameters: [
            parameter('body', type, {
              line: 3,
              annotations: ['RequestBody'],
              annotationEntries: [annotation('RequestBody')],
            }),
          ],
        }),
      ],
    }).length === 1;

  it.each([
    {
      title: 'an untyped constraint',
      members: [member('String', [{ name: 'NotBlank', arguments: [] }])],
      expected: true,
    },
    {
      title: 'a type that contains itself',
      members: [member('Order', [annotation('Valid')])],
      expected: false,
    },
    {
      title: 'a member without a type or annotations',
      members: [member(undefined), member(undefined, [annotation('Valid')])],
      expected: false,
    },
  ])('reads $title', ({ members, expected }) => {
    const classes = [body('Order', members, { supers: ['()'] })];

    expect(reported(classes, 'Order')).toBe(expected);
  });

  it('reads no names from a body without a type', () => {
    expect(reported([], undefined)).toBe(false);
  });
});
