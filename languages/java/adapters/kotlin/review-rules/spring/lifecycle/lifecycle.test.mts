import { describe, expect, it } from 'vitest';
import { fn, klass, property } from '../test-support/spring-test-facts.mts';
import {
  annotation,
  invocation,
  memberScopes,
  reported,
} from '../rules/unit/test-support/rule-facts.mts';

const COMPONENT = annotation('org.springframework.stereotype.Component');

describe('SpringStartupCleanup in Kotlin', () => {
  it('skips calls on the bean itself and function references', () => {
    const found = reported(
      {
        classes: [klass('Server', { annotations: [COMPONENT] })],
        functions: [
          fn('boot', {
            owner: 'Server',
            annotationEntries: [annotation('jakarta.annotation.PostConstruct')],
          }),
        ],
        scopes: memberScopes('Server', 'boot'),
        invocations: [
          invocation('NioEventLoopGroup', { receiver: 'io.netty.channel.nio', line: 2 }),
          invocation('bind', { receiver: 'bootstrap', line: 3 }),
          invocation('start', { line: 4 }),
          invocation('start', { receiver: 'this', line: 5 }),
          invocation('connect', { receiver: 'super', line: 6 }),
          invocation('bind', { receiver: 'Bootstrap', reference: true, line: 7 }),
        ],
      },
      { rules: ['SpringStartupCleanup'] },
    );

    expect(found).toEqual(['3 Server.boot.bind']);
  });
});

describe('SpringUnreleasedResource in Kotlin', () => {
  it('leaves a resource that a bean function exposes to the container', () => {
    const executor = (assignedTo: string) =>
      invocation('newCachedThreadPool', {
        receiver: 'java.util.concurrent.Executors',
        scope: 0,
        assignedTo,
      });
    const found = reported(
      {
        classes: [klass('Pools', { annotations: [COMPONENT] })],
        properties: [
          property('shared', 'Pools', { line: 2 }),
          property('hidden', 'Pools', { line: 3 }),
        ],
        functions: [
          fn('pool', {
            owner: 'Pools',
            returns: 'shared',
            annotationEntries: [annotation('org.springframework.context.annotation.Bean')],
          }),
          fn('other', { owner: 'Pools', returns: 'hidden', line: 5 }),
        ],
        scopes: memberScopes('Pools'),
        invocations: [executor('shared'), executor('hidden')],
      },
      { rules: ['SpringUnreleasedResource'] },
    );

    expect(found).toEqual(['3 Pools.hidden']);
  });
});
