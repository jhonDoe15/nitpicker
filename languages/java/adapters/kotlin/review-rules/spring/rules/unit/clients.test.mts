import { describe, expect, it } from 'vitest';
import { fn, importOf, klass, parameter, type Loose } from '../../../test-support/loose-facts.mts';
import { scope } from '../../test-support/spring-test-facts.mts';
import { annotation, invocation, memberScopes, reported } from './test-support/rule-facts.mts';

const CLIENT = 'org.springframework.web.client';
const IMPORTS = [
  importOf(`${CLIENT}.RestTemplate`),
  importOf(`${CLIENT}.RestClient`),
  importOf('org.springframework.boot.web.client.RestTemplateBuilder'),
  importOf('reactor.netty.http.client.HttpClient'),
];
const HTTP_CLIENT = 'HttpClient';
const TEMPLATE = 'RestTemplate';
const BEAN = annotation('org.springframework.context.annotation.Bean');

function missingTimeouts(invocations: Loose[], scopes: Loose[] = []): string[] {
  return reported(
    {
      imports: IMPORTS,
      classes: [klass('Clients')],
      functions: [
        fn('build', {
          owner: 'Clients',
          annotationEntries: [BEAN],
          parameters: [parameter('legacy', TEMPLATE), parameter('templateUrl', 'String')],
        }),
      ],
      scopes: [...memberScopes('Clients', 'build'), ...scopes],
      invocations,
    },
    { rules: ['SpringHttpClientTimeouts'] },
  );
}

const create = (receiver: string, line: number, overrides: Loose = {}): Loose =>
  invocation('create', { receiver, line, ...overrides });

describe('SpringHttpClientTimeouts in Kotlin', () => {
  it('passes a template that its own scope function configures', () => {
    const found = missingTimeouts(
      [
        invocation(TEMPLATE, { line: 2, after: ['apply'] }),
        invocation('setRequestFactory', { scope: 2, line: 3 }),
        invocation('setRequestFactory', { scope: 3, line: 7 }),
        invocation(TEMPLATE, { line: 8 }),
        invocation('RestTemplateBuilder', { line: 9 }),
      ],
      [
        scope(2, 'lambda', { parent: 1, host: 'apply', qualifier: 'RestTemplate()', line: 2 }),
        scope(3, 'lambda', { parent: 1, host: 'run', line: 7 }),
      ],
    );

    expect(found).toEqual(['8 Clients.build.RestTemplate', '9 Clients.build.RestTemplateBuilder']);
  });

  it('passes a Spring client that wraps a configured template', () => {
    const wrapping = (text: string, line: number) =>
      create('RestClient', line, { arguments: [{ text }] });
    const found = missingTimeouts([
      create('RestClient', 2),
      wrapping('RestTemplate(factory)', 3),
      wrapping('legacy', 4),
      wrapping('sharedTemplate', 5),
      wrapping('baseUrl', 6),
      wrapping('templateUrl', 7),
    ]);

    expect(found).toEqual([
      '2 Clients.build.create',
      '6 Clients.build.create',
      '7 Clients.build.create',
    ]);
  });

  it('reports a Reactor client that sets no response timeout', () => {
    const found = missingTimeouts([
      create(HTTP_CLIENT, 2),
      create(HTTP_CLIENT, 3, { after: ['responseTimeout'] }),
      create(HTTP_CLIENT, 4, { after: ['apply'] }),
      create(HTTP_CLIENT, 5, { assignedTo: 'client' }),
      invocation('responseTimeout', { receiver: 'client', line: 6 }),
    ]);

    expect(found).toEqual(['2 Clients.build.create']);
  });
});
