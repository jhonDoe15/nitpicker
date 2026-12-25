import { describe, expect, it } from 'vitest';
import { fn, klass, parameter } from '../../../test-support/loose-facts.mts';
import { scope, sourceFile } from '../../test-support/spring-test-facts.mts';
import { QUERY_RULES } from '../queries.mts';
import { annotation, imported, reportedBy } from '../unit/test-support/data-findings.mts';

const REPOSITORY = 'org.springframework.data.jpa.repository.JpaRepository';
const OWNER = 'Audit';
const METHOD = 'open';
const REPOSITORY_NAME = 'Orders';
const FILTER = 'filter';
const QUERY = 'findByRegion';

describe('SpringDataFilterInQuery on a filter of loaded rows', () => {
  it('takes the step chained on the query, not a bare call of the same name', () => {
    const source = sourceFile({
      imports: imported(REPOSITORY),
      classes: [
        klass(REPOSITORY_NAME, {
          kind: 'interface',
          supers: ['JpaRepository'],
          genericSupers: ['JpaRepository<Order, Long>'],
        }),
        klass('Order', {
          annotations: [annotation('jakarta.persistence.Entity')],
          primaryParameters: [parameter(METHOD, 'Boolean', { property: 'val' })],
        }),
        klass(OWNER, {
          primaryParameters: [parameter('orders', REPOSITORY_NAME, { property: 'val' })],
        }),
      ],
      functions: [
        fn(QUERY, { owner: REPOSITORY_NAME, hasBody: false, returnType: 'List<Order>' }),
        fn(METHOD, { owner: OWNER, line: 3 }),
      ],
      scopes: [
        scope(0, 'class', { name: OWNER, qualified: OWNER }),
        scope(1, 'fun', { parent: 0, name: METHOD, line: 3 }),
      ],
      invocations: [
        { line: 4, scope: 1, name: QUERY, receiver: 'orders', after: [FILTER], arguments: [] },
        { line: 5, scope: 1, name: FILTER, arguments: [] },
        {
          line: 5,
          scope: 1,
          name: FILTER,
          receiver: `orders.${QUERY}()`,
          previous: { name: QUERY, arguments: [] },
          arguments: [
            { text: '{ it.open }', lambda: true, reads: [{ name: 'it', member: METHOD }] },
          ],
        },
      ],
    });

    expect(reportedBy(QUERY_RULES, source)).toEqual([
      'SpringDataDerivedQuery:Orders.findByRegion @1',
      'SpringDataFilterInQuery:Audit.open.findByRegion @4',
    ]);
  });
});
