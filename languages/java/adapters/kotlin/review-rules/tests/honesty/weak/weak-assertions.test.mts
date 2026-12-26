import { WEAK_RULE } from '../../../../../../catalog/kotlin/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import { present } from '../../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { scanTestFile } from '../../discovery/test-units.mts';
import { receiverStart } from './call-scan.mts';
import { chainedExactly } from './later/exact-checks.mts';
import { JUNIT_HEAD, KOTEST_HEAD, rulesOf, summaryOf } from '../../../test-support/sources.mts';

const FIRST_BODY_LINE = 12;
const MARK = ' // weak';
function inTest(body: string): string {
  return `${JUNIT_HEAD}class OrderTest {
    @Test
    fun checks() {
${body}
    }
}
`;
}
function flagged(body: string): string[] {
  const lines = body.split('\n');
  return rulesOf(inTest(body), WEAK_RULE).map((entry) =>
    (lines[Number(entry.split('@')[1]) - FIRST_BODY_LINE] ?? '').replace(MARK, '').trim(),
  );
}
function marked(body: string): string[] {
  return body
    .split('\n')
    .filter((line) => line.endsWith(MARK))
    .map((line) => line.replace(MARK, '').trim());
}

describe('weak assertions in JUnit tests', () => {
  it('reads calls named after inherited object members without a crash', () => {
    const body = `        assertEquals("10", value.toString(16))
        constructor(value)
        value.valueOf(1)
        value.hasOwnProperty("id")
        assertTrue(order != null) // weak`;

    expect(flagged(body)).toEqual(marked(body));
  });

  it.each([
    [
      'a not-null check that guards nothing later in the test',
      `        assertNotNull(order) // weak
        assertNotNull(customer, "customer") // weak
        assertNotNull("shipment", shipment) // weak
        assertTrue(invoice != null) // weak
        assertFalse(receipt == null) // weak
        assertThat(parcel).isNotNull() // weak
        basket.shouldNotBeNull() // weak
        buyer shouldNotBe null // weak
        Assertions.assertNotNull(qa) // weak
        kotlin.test.assertNotNull(qb) // weak
        org.junit.Assert.assertNotNull(qc) // weak
        qd // weak
            .shouldNotBeNull()
        val copy = other.shipment`,
    ],
    [
      'a not-null check that Kotlin smart-casts for a later use of the same value',
      `        assertNotNull(order)
        assertEquals(1, order.id)
        assertNotNull(order.customer, "customer")
        assertEquals("a", order.customer.name)
        assertTrue(invoice != null)
        assertEquals(1, invoice.lines)
        assertFalse(receipt == null)
        assertEquals(1, receipt!!.total)
        shipment.shouldNotBeNull()
        shipment.id shouldBe 1
        parcel shouldNotBe null
        parcel.weight shouldBe 2`,
    ],
    [
      'a not-null check whose result or block is used, and assertions that check a value',
      `        val id = assertNotNull(order).id
        val name = assertNotNull(customer)
        assertNotNull(invoice) { assertEquals(1, it.lines) }
        assertNotNull(receipt).total
        assertThat(shipment).isNotNull().isEqualTo(expected)
        assertThat(parcel).isEqualTo(expected)
        assertEquals(expected, actual)
        assertTrue(ready)
        println("assertNotNull(x) and x shouldNotBe null")
        // assertNotNull(y)
        assertNotEquals(null, z)
        x.shouldNotBeNull() shouldBe 3
        list.shouldNotBeEmpty() shouldHaveSize 3
        list.shouldNotBeEmpty() shouldContainExactly listOf(1)`,
    ],
    [
      'a not-null check that is not guarded by the same name on another receiver',
      `        assertNotNull(shipment) // weak
        val other = backup.shipment
        val again = shipments`,
    ],
    [
      'a presence check followed by an assertion on the next line',
      `        x.shouldNotBeNull() // weak
        y shouldBe 3
        list.shouldNotBeEmpty() // weak
        other shouldHaveSize 3`,
    ],
    [
      'a check on a literal that names no value to follow later',
      `        assertTrue("abc".isNotEmpty()) // weak`,
    ],
    [
      'a check that only says something is there',
      `        assertTrue(items.isNotEmpty()) // weak
        assertTrue(text.isNotBlank()) // weak
        assertFalse(rows.isEmpty()) // weak
        assertFalse(label.isBlank(), "label") // weak
        assertTrue(cells.size > 0) // weak
        assertTrue(cols.size >= 1) // weak
        assertTrue(names.size != 0, "names") // weak
        assertTrue(0 < tags.size) // weak
        assertTrue(word.length > 0) // weak
        assertTrue(files.count() > 0) // weak
        assertNotEquals(0, lines.size) // weak
        assertNotEquals(paths.size, 0L) // weak
        keys.shouldNotBeEmpty() // weak
        words.shouldHaveAtLeastSize(1) // weak
        ids.size shouldBeGreaterThan 0 // weak
        users shouldNotBe emptyList() // weak
        roles shouldNotBe emptySet<String>() // weak
        title shouldNotBe "" // weak
        assertThat(entries).isNotEmpty() // weak
        assertThat(heading).isNotBlank() // weak
        assertThat(records).hasSizeGreaterThan(0) // weak
        assertThat(rows2).hasSizeGreaterThanOrEqualTo(1) // weak
        assertThat(data.size).isPositive() // weak
        assertThat(data.size).isGreaterThan(0) // weak`,
    ],
    [
      'a guard followed by an exact check on the same value, next to guards that stay weak',
      `        assertThat(result).isNotNull()
        assertThat(result.count).isEqualTo(3)
        assertTrue(items.isNotEmpty())
        assertThat(items).isNotEmpty()
        assertThat(items).containsExactly("a")
        tags.shouldNotBeEmpty()
        tags shouldContainExactly listOf("x")
        assertThat(timer).isNotNull() // weak
        assertTrue(timer.count >= 1)
        assertThat(rows).isNotEmpty() // weak
        assertEquals(2, others.size)
        assertEquals(1, cols.size)
        assertFalse(cols.isEmpty()) // weak`,
    ],
    [
      'a guard whose later check is not an exact check of the same value',
      `        assertThat(order).isNotNull() // weak
        assertEquals(3, other.count, "order $order")
        assertThat(user).isNotNull() // weak
        assertTrue(user.active && other.count == 1)
        assertThat(page).isNotNull() // weak
        val empty = page.lines.isEmpty()
        assertThat(cart).isNotNull()
        assertThat(cart.total)
            .isEqualTo(3)
        assertThat(job).isNotNull() // weak
        assertNull(job)`,
    ],
    [
      'a check on the contents or the exact length',
      `        assertTrue(items.isEmpty())
        assertTrue(items.size > 1)
        assertTrue(items.size >= 2 && ready)
        assertEquals(2, items.size)
        assertNotEquals(1, items.size)
        assertFalse(items.contains("a"))
        items.shouldBeEmpty()
        items shouldContainExactly listOf(1)
        items.size shouldBeGreaterThan 1
        val first = items.shouldNotBeEmpty().first()
        assertThat(items).isNotEmpty().hasSize(2)
        assertThat(items).hasSizeGreaterThan(1)
        assertThat(items.size).isEqualTo(2)
        assertThat(items.size).isGreaterThan(1)`,
    ],
    [
      'a mock call verified with a wildcard for every argument',
      `        verify { mailer.send(any(), any()) } // weak
        coVerify { repo.save(any<Order>()) } // weak
        verify(exactly = 2) { mailer.send(any(), anyString()) } // weak
        verify(atLeast = 1) { mailer.send(ofType<Order>()) } // weak
        verify(mailer).send(any(), anyInt()) // weak
        verify(mailer, times(2)).send(any(), any<Order>()) // weak
        verify(mailer, atLeastOnce()).send(anyString()) // weak
        then(mailer).should().send(any()) // weak
        then(mailer).should(times(2)).send(anyOrNull()) // weak`,
    ],
    [
      'each verified call of a block that only uses wildcards',
      `        verify {
            mailer.send(any()) // weak
            audit.record(order, any())
            audit.close(any()) // weak
        }`,
    ],
    [
      'a verified call with an argument, no arguments, or a negative check',
      `        verify { mailer.send(order, any()) }
        verify { mailer.flush() }
        verify(exactly = 1) { mailer.send(eq(order)) }
        verify(exactly = 0) { mailer.send(any(), any()) }
        verify(inverse = true) { mailer.send(any()) }
        verify(atMost = 1) { mailer.send(any()) }
        verify { mailer wasNot Called }
        verify { mailer.send(listOf(any())) }
        verify { mailer.send(audit.mark(any())) }
        verify { mailer.send(order).also { audit.mark(any()) } }
        coVerify(exactly = 0) { repo.save(any<Order>()) }
        verify(mailer).send(order)
        verify(mailer).flush()
        verify(mailer, never()).send(any())
        verify(mailer, times(0)).send(any())
        verify(mailer, atMostOnce()).send(any())
        then(mailer).should(never()).send(any())
        then(mailer).should().send(order)`,
    ],
  ])('reports exactly the marked lines for %s', (_name, body) => {
    expect(flagged(body)).toEqual(marked(body));
  });
});

describe('weak assertions in Kotest specs', () => {
  it('reports the weak forms in a leaf test and not in a test that asserts values', () => {
    const text = `${KOTEST_HEAD}class OrderSpec : FunSpec({
    test("weak") {
        order.shouldNotBeNull()
        items.shouldNotBeEmpty()
        verify { mailer.send(any()) }
    }
    test("strong") {
        items shouldContainExactly listOf(1)
        verify { mailer.send(order) }
    }
})
`;

    expect(summaryOf(text)).toEqual(Array(3).fill(`${WEAK_RULE} OrderSpec > weak`));
  });
});

describe('guards confirmed by a later check', () => {
  it.each([
    [
      'an exact link earlier in the chain or a local derived from the guarded value',
      `        assertThat(order).isEqualTo(expected).isNotNull()
        assertThat(items).containsExactly("a").isNotEmpty()
        assertThat(customer).isNotNull()
        val name = customer.name
        val initial = name.first()
        assertEquals('a', initial)
        assertThat(lines).isNotEmpty()
        for (line in lines) {
            assertEquals("ok", line.status)
        }`,
    ],
    [
      'an exact check in the same block that passes the name as an argument',
      `        assertThat(order).isNotNull()
        send(
            order = copy,
        )
        items.forEach { item -> audit(item) }
        assertEquals(3, order.count)`,
    ],
    [
      'a check in another branch, in a lambda that shadows the name, or after a reassignment',
      `        if (flag) {
            assertThat(order).isNotNull() // weak
        } else {
            assertEquals(3, order.count)
        }
        assertThat(user).isNotNull() // weak
        users.forEach { user -> assertEquals(1, user.id) }
        assertThat(page).isNotNull() // weak
        page = next()
        assertEquals(1, page.number)`,
    ],
    [
      'a method in the asserted expression that looks like an exact link',
      `        assertThat(list.filter { it.contains("x") }).isNotEmpty() // weak
        assertThat(regex.matches(text)).isNotNull() // weak
        assertThat(stub.returns(1)).isNotEmpty() // weak`,
    ],
  ])('reports exactly the marked lines for %s', (_name, body) => {
    expect(flagged(body)).toEqual(marked(body));
  });
});

describe('weak assertions at the edges of a chain', () => {
  it.each([
    '        order?.id.shouldNotBeNull()',
    '        assertThat(order.items()).hasSizeGreaterThanOrEqualTo(1)',
  ])('reports %s', (line) => {
    expect(flagged(`${line} // weak`)).toEqual([line.trim()]);
  });

  it.each([
    '        verify(repository).saved',
    '        orders.size shouldBeGreaterThan 3',
    '        orders.size shouldBeGreaterThanOrEqual 2',
    '        orders shouldHaveAtLeastSize 2',
    '        assertThat(order.total).isGreaterThan(0)',
    '        assertThat(order.total).isPositive()',
  ])('allows %s', (line) => {
    expect(flagged(line)).toEqual([]);
  });

  it('reports a check that ends a file without a closing brace', () => {
    const text = `${JUNIT_HEAD}class OrderTest {
    @Test
    fun checks() {
        order.items.shouldNotBeEmpty()`;

    expect(rulesOf(text, WEAK_RULE)).toEqual(['OrderTest.checks@12']);
  });

  it('starts a receiver at a closing bracket that nothing opens', () => {
    const scanned = present(scanTestFile('orders).size'));

    expect(receiverStart(scanned, 'orders).size'.length)).toBe('orders).'.length);
  });

  it('reads an exact check through a chain that never calls assertThat', () => {
    expect(chainedExactly('order.items().isEqualTo(3)')).toBe(true);
  });
});

describe('size assertions that lack their usual parts', () => {
  it('judges a bound without a value and a size that should not be zero', () => {
    const body = ['assertThat(list).hasSizeGreaterThan()', 'items.size shouldNotBe 0'];

    expect(flagged(body.join('\n'))).toEqual(['items.size shouldNotBe 0']);
  });
});

describe('weak assertions in expression-body tests', () => {
  it.each([
    'fun checks() = assertNotNull(order)',
    'fun checks(): Unit = assertNotNull(order)',
    'fun checks() =\n        Assertions.assertNotNull(order)',
    'fun checks() = order.shouldNotBeNull()',
    'fun checks() = order shouldNotBe null',
    'fun checks() = order.lines.shouldNotBeEmpty()',
  ])('reports %j', (test) => {
    const source = `${JUNIT_HEAD}class OrderTest {\n    @Test\n    ${test}\n}\n`;

    expect(rulesOf(source, WEAK_RULE)).toHaveLength(1);
  });
});
