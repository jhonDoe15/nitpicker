import { describe, expect, it } from 'vitest';
import { fn, klass, property } from '../../test-support/spring-test-facts.mts';
import { annotation, invocation, memberScopes, reported } from './test-support/rule-facts.mts';

const COMPONENT = annotation('org.springframework.stereotype.Component');
const VALUE = annotation('org.springframework.beans.factory.annotation.Value', '"x"');
const BEAN = annotation('org.springframework.context.annotation.Bean');
const SCOPE = 'org.springframework.context.annotation.Scope';

describe('SpringConstructorInjection in Kotlin', () => {
  it('reports a value setter and passes a bean factory with a value', () => {
    const found = reported(
      {
        functions: [
          fn('setName', { owner: 'Shop', line: 3, annotationEntries: [VALUE] }),
          fn('client', { owner: 'Shop', line: 6, annotationEntries: [BEAN, VALUE] }),
        ],
      },
      { rules: ['SpringConstructorInjection'] },
    );

    expect(found).toEqual(['3 Shop.setName']);
  });
});

describe('SpringBeanCollectionState in Kotlin', () => {
  it.each([
    { scoped: [], expected: ['2 Carts.items'] },
    { scoped: [annotation(SCOPE, '"singleton"')], expected: ['2 Carts.items'] },
    { scoped: [annotation(SCOPE, '"prototype"')], expected: [] },
  ])('follows the declared scope $scoped', ({ scoped, expected }) => {
    const found = reported(
      {
        classes: [klass('Carts', { annotations: [COMPONENT, ...scoped] })],
        properties: [property('items', 'Carts', { line: 2, initializer: 'mutableMapOf' })],
        functions: [fn('add', { owner: 'Carts' })],
        scopes: memberScopes('Carts', 'add'),
        invocations: [invocation('put', { receiver: 'items' })],
      },
      { rules: ['SpringBeanCollectionState'] },
    );

    expect(found).toEqual(expected);
  });
});

describe('SpringImmutableBeans in Kotlin', () => {
  const shared = ['2 Carts.owner', '3 Carts.made'];
  const unshared = ['3 Carts.made'];

  it.each([
    { scoped: [], expected: shared },
    { scoped: [annotation(SCOPE, '"singleton"')], expected: shared },
    { scoped: [annotation(SCOPE, 'ConfigurableBeanFactory.SCOPE_SINGLETON')], expected: shared },
    { scoped: [annotation(SCOPE, '"application"')], expected: shared },
    { scoped: [annotation(SCOPE, 'WebApplicationContext.SCOPE_APPLICATION')], expected: shared },
    { scoped: [annotation(SCOPE, '"prototype"')], expected: unshared },
    { scoped: [annotation(SCOPE, 'ConfigurableBeanFactory.SCOPE_PROTOTYPE')], expected: unshared },
    {
      scoped: [annotation('org.springframework.batch.core.configuration.annotation.StepScope')],
      expected: unshared,
    },
  ])('leaves the fields of an unshared bean alone for $scoped', ({ scoped, expected }) => {
    const found = reported(
      {
        classes: [
          klass('Carts', { annotations: [COMPONENT, ...scoped] }),
          klass('Carts.Companion', { kind: 'companion' }),
        ],
        properties: [
          property('owner', 'Carts', { line: 2, var: true }),
          property('made', 'Carts.Companion', { line: 3, var: true }),
        ],
      },
      { rules: ['SpringImmutableBeans'] },
    );

    expect(found).toEqual(expected);
  });
});
