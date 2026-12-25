import { describe, expect, it } from 'vitest';
import { fn, klass, parameter, property, type Loose } from '../../../test-support/loose-facts.mts';
import { scope } from '../../test-support/spring-test-facts.mts';
import { invocation, memberScopes, reported } from './test-support/rule-facts.mts';

const RUN_UPDATE = 'executeUpdate';
const READ_ONLY = {
  name: 'org.springframework.transaction.annotation.Transactional',
  arguments: [{ name: 'readOnly', text: 'true' }],
};
const REPOSITORY = klass('Orders', {
  kind: 'interface',
  supers: ['org.springframework.data.jpa.repository.JpaRepository'],
});

function readOnlyWrites(invocations: Loose[], overrides: Loose = {}): string[] {
  return reported(
    {
      classes: [
        REPOSITORY,
        klass('Ledger'),
        klass('Row', { annotations: [{ name: 'Entity', arguments: [] }] }),
        klass('View', { annotations: [{ name: 'Tag', arguments: [] }] }),
      ],
      functions: [
        fn('adjust', {
          owner: 'Orders',
          annotationEntries: [{ name: 'Modifying', arguments: [] }],
        }),
        fn('read', {
          owner: 'Ledger',
          annotationEntries: [READ_ONLY],
          parameters: [
            parameter('orders', 'Orders'),
            parameter('query', 'jakarta.persistence.Query'),
            parameter('manager', 'jakarta.persistence.EntityManager'),
            parameter('text', 'String'),
            parameter('jdbc', 'org.springframework.jdbc.core.JdbcTemplate'),
          ],
        }),
        fn('later', { owner: 'Ledger', local: true }),
      ],
      scopes: [...memberScopes('Ledger', 'read'), scope(2, 'fun', { name: 'later', parent: 1 })],
      invocations,
      ...overrides,
    },
    { rules: ['SpringTransactionalReadOnlyWrite'] },
  );
}

const on = (receiver: string, name: string, line: number, overrides: Loose = {}): Loose =>
  invocation(name, { receiver, line, ...overrides });

describe('database writes in a read-only transaction', () => {
  it('reads modifying queries, executed queries and statement constants', () => {
    const found = readOnlyWrites(
      [
        on('orders', 'adjust', 2),
        on('query', RUN_UPDATE, 3),
        on('manager.createQuery("delete from Row")', RUN_UPDATE, 4),
        on('text.createQuery("x")', RUN_UPDATE, 5),
        invocation(RUN_UPDATE, { line: 6 }),
        on('jdbc', 'execute', 7, { arguments: [{ text: 'PURGE' }] }),
      ],
      { properties: [property('PURGE', 'Ledger', { literalText: '"delete from rows"' })] },
    );

    expect(found).toEqual([
      '2 Ledger.read.adjust',
      '3 Ledger.read.executeUpdate',
      '4 Ledger.read.executeUpdate',
      '7 Ledger.read.execute',
    ]);
  });
});

describe('changes to loaded entities in a read-only transaction', () => {
  const load = on('orders', 'findById', 2, { assignedTo: 'row' });
  const local = (type?: string) => ({ locals: [{ name: 'row', scope: 1, line: 2, type }] });

  it.each([
    { case: 'a local without a type', facts: local(), expected: ['3 Ledger.read.setName'] },
    { case: 'an entity', facts: local('Row'), expected: ['3 Ledger.read.setName'] },
    { case: 'a class that is no entity', facts: local('View'), expected: [] },
    { case: 'no recorded locals', facts: {}, expected: [] },
  ])('reads a setter on $case', ({ facts, expected }) => {
    expect(readOnlyWrites([load, on('row', 'setName', 3)], facts)).toEqual(expected);
  });

  it('passes a local that is assigned again', () => {
    const again = invocation('row', { assign: true, line: 3 });

    expect(readOnlyWrites([load, again, on('row', 'setName', 4)], local())).toEqual([]);
  });

  it('leaves a local of an enclosing function to that function', () => {
    const inner = on('row', 'setName', 4, { scope: 2 });

    expect(readOnlyWrites([load, inner], local())).toEqual([]);
  });
});
