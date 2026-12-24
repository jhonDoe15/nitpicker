import { CLOCK_RULE } from '../../../../../../catalog/kotlin/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import { rulesOf } from '../../../test-support/sources.mts';

const reads = (text: string) => rulesOf(text, CLOCK_RULE);

const HEAD = `package demo.orders

import java.time.Clock
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.Date
import org.junit.jupiter.api.Test

`;

describe('Kotlin tests that read the real clock', () => {
  it('reports now() without a clock and the system clock factories', () => {
    const text = `${HEAD}class StampTest {
    @Test
    fun reads() {
        val a = Instant.now()
        val b = LocalDate.now(ZoneId.of("UTC"))
        val c = java.time.LocalDateTime.now()
        val d = System.currentTimeMillis()
        val e = Clock.systemUTC()
        val f = Clock.system(ZoneId.systemDefault())
        val g = InstantSource.system()
        val h = Date()
        val i = kotlinx.datetime.Clock.System.now()
        val j = OffsetTime.now(ZoneOffset.UTC)
        assertEquals(expected, "$a $b $c $d $e $f $g $h $i $j")
    }
}
`;

    expect(reads(text)).toEqual([
      'StampTest.reads@13',
      'StampTest.reads@14',
      'StampTest.reads@15',
      'StampTest.reads@16',
      'StampTest.reads@17',
      'StampTest.reads@18',
      'StampTest.reads@19',
      'StampTest.reads@20',
      'StampTest.reads@21',
      'StampTest.reads@22',
    ]);
  });

  it('allows a fixed clock, monotonic time and a Date that is not java.util', () => {
    const text = `${HEAD.replace('import java.util.Date', 'import java.sql.Date')}class FixedTest {
    private val clock = Clock.fixed(Instant.parse("2024-01-01T00:00:00Z"), ZoneId.of("UTC"))

    @Test
    fun fixed() {
        val a = Instant.now(clock)
        val b = LocalDate.now(fixedClock)
        val c = System.nanoTime()
        val d = TimeSource.Monotonic.markNow()
        val e = measureTime { work() }
        val f = Date()
        println("$a $b $c $d $e $f")
    }
}
`;

    expect(reads(text)).toEqual([]);
  });

  it('allows reads that only measure time', () => {
    const text = `${HEAD}class MeasureTest {
    @Test
    fun elapsed() {
        val start = System.currentTimeMillis()
        work()
        val took = System.currentTimeMillis() - start
        assertTrue(took < 100)
    }

    @Test
    fun deadline() {
        val deadline = Instant.now().plusSeconds(5)
        while (Instant.now().isBefore(deadline)) {
            if (done()) break
        }
        do {
            work()
        } while (Instant.now() < deadline)
    }

    @Test
    fun between() {
        val begin = Instant.now()
        work()
        val end = Instant.now()
        assertTrue(Duration.between(begin, end).toMillis() < 100)
        assertTrue(Instant.now().isAfter(begin))
        assertTrue(begin.compareTo(Instant.now()) <= 0)
        assertTrue(System.currentTimeMillis() > 5)
    }

    @Test
    fun plusDeadline() {
        val end = System.currentTimeMillis() + 1000
        while (System.currentTimeMillis() < end) {
            if (done()) break
        }
    }
}
`;

    expect(reads(text)).toEqual([]);
  });

  it('reports a local that is used for more than measuring', () => {
    const text = `${HEAD}class StartTest {
    @Test
    fun used() {
        val start = Instant.now()
        val order = service.create(start)
        val took = Instant.now() - start
        assertEquals(start, order.createdAt)
    }

    @Test
    fun mixed() {
        val now = LocalDate.now()
        assertEquals(now, service.today())
    }

    @Test
    fun unused() {
        val stamp = Instant.now()
    }
}
`;

    expect(reads(text)).toEqual(['StartTest.used@13', 'StartTest.mixed@21']);
  });

  it('allows an instant that only marks presence or bases relative values', () => {
    const text = `${HEAD}class MarkerTest {
    private val clock = Clock.fixed(Instant.now(), ZoneId.of("UTC"))

    @Test
    fun marks() {
        meta.setDeletionTimestamp(Instant.now())
        meta.setCreatedAt(Instant.now().plusSeconds(10))
        val now = Instant.now()
        first.setCreationTimestamp(now)
        second.setCreationTimestamp(now.plusSeconds(10))
        third.setCreationTimestamp(now.minus(Duration.ofSeconds(5)))
    }
}
`;

    expect(reads(text)).toEqual([]);
  });

  it('reports instants that reach the subject and dates near midnight', () => {
    const text = `${HEAD}class BoundaryTest {
    @Test
    fun reaches() {
        val now = Instant.now()
        first.setCreationTimestamp(now)
        assertEquals(now, service.created())
        validator.check(LocalDate.now().plusDays(1))
        meta.setDeletionTimestamp(LocalDate.now().atStartOfDay())
        meta.setSeen(Instant.now())
        meta.setSeenAt(Instant.now().toEpochMilli())
        meta.setBirthDate(LocalDate.now().minusYears(51))
    }
}
`;

    expect(reads(text)).toEqual(['BoundaryTest.reaches@13', 'BoundaryTest.reaches@16']);
  });

  it('skips a file that fakes the time statically', () => {
    const text = `${HEAD}import io.mockk.mockkStatic

class FakedTest {
    @Test
    fun faked() {
        mockkStatic(Instant::class)
        assertEquals(Instant.EPOCH, Instant.now())
        assertNotNull(LocalDate.now())
    }
}
`;

    expect(reads(text)).toEqual([]);
    expect(reads(text.replace('Instant::class', 'Clock::class'))).toEqual([]);
    expect(reads(text.replace('mockkStatic(Instant::class)', 'mockkStatic(Foo::class)'))).toEqual([
      'FakedTest.faked@16',
      'FakedTest.faked@17',
    ]);
  });

  it.each([
    [
      'a plain test body',
      `    @Test
    fun fills() {
        val stamp = Instant.now()
        val order = Order(
            createdAt = stamp,
            updatedAt = Instant.now(),
        )
        repository.save(order)
        users.create("a", LocalDate.now())
        val seen = System.currentTimeMillis()
        order.seen = seen
        assertEquals(seen, repository.find().seen)
        val due = LocalDate.now()
        order.setDue(due)
        assertThat(repository.find().due).isEqualTo(due)
        assertEquals("open", repository.status())
    }
`,
    ],
    [
      'a wrapped test body',
      `    @Test
    fun wrapped() = runTest {
        service.create(Instant.now())
        assertEquals("open", service.status())
    }
`,
    ],
  ])('allows a read that only fills a fixture, an argument or a property: %s', (_name, body) => {
    expect(reads(`${HEAD}class FillTest {\n${body}}\n`)).toEqual([]);
  });

  it('reports a read an assertion compares, directly or through a local or a wrapper', () => {
    const text = `${HEAD}class CompareTest {
    @Test
    fun compares() {
        assertEquals(
            LocalDate.now(),
            service.today(),
        )
        val start = Instant.now()
        repository.save(start)
        assertThat(repository.find().created)
            .isEqualTo(start)
        repository.find().day shouldBe LocalDate.now()
        repository.saved = Instant.now()
    }

    @Test
    fun wrapped() = runTest {
        val now = Instant.now()
        service.create(now)
        assertEquals(now, service.created())
    }

    private fun current() = Instant.now()

    private fun today(): LocalDate {
        return LocalDate.now()
    }

    @Test
    fun destructured() {
        val (stamp, count) = Pair(Instant.now(), 1)
        assertEquals(stamp, order.created)
    }
}
`;

    expect(reads(text)).toEqual([
      'CompareTest.compares@14',
      'CompareTest.compares@17',
      'CompareTest.compares@21',
      'CompareTest.compares@22',
      'CompareTest.wrapped@27',
      'CompareTest.current@32',
      'CompareTest.today@35',
      'CompareTest.destructured@40',
    ]);
  });

  it('reports a subtraction of a constant and a between of a user method', () => {
    const text = `${HEAD}class AgeTest {
    @Test
    fun constants() {
        val cutoff = System.currentTimeMillis() - 60_000
        val recent = Instant.now().toEpochMilli() - 1000
        val limit = System.currentTimeMillis() - TIMEOUT_MS
        val late = Instant.now() - Duration.ofMinutes(5)
        assertEquals(expected, "$cutoff $recent $limit $late")
    }

    @Test
    fun users() {
        assertTrue(schedule.between(Instant.now(), other))
        assertTrue(Duration.between(Instant.now(), other).isZero)
        assertTrue(Instant.now().toEpochMilli() - then.toEpochMilli() > 1)
    }
}
`;

    expect(reads(text)).toEqual([
      'AgeTest.constants@13',
      'AgeTest.constants@14',
      'AgeTest.constants@15',
      'AgeTest.constants@16',
      'AgeTest.users@22',
    ]);
  });
});

describe('Kotlin clock reads at the edges of a measurement', () => {
  it.each([
    { statement: 'val waited = start - System.currentTimeMillis()', reported: false },
    { statement: 'val waited = clock.millis() - System.currentTimeMillis()', reported: false },
    {
      statement: 'val waited = Instant.now().toEpochMilli() - System.currentTimeMillis()',
      reported: false,
    },
    { statement: 'val waited = 1000 - System.currentTimeMillis()', reported: true },
    { statement: 'val waited = LIMIT - System.currentTimeMillis()', reported: true },
    { statement: 'val waited = Instant.now().epochSecond', reported: true },
    { statement: 'val order = build { Order(Instant.now()) }.copy()', reported: false },
  ])('judges $statement', ({ statement, reported }) => {
    const text = `${HEAD}class EdgeTest {
    @Test
    fun runs() {
        ${statement}
        assertEquals(1, waited)
    }
}
`;

    expect(reads(text).length === 0).toBe(!reported);
  });

  it('reads Date from a star import of java.util', () => {
    const text = `package demo

import java.util.*
import org.junit.jupiter.api.Test

class DateTest {
    @Test
    fun reads() {
        assertEquals(1, Date())
    }
}
`;

    expect(reads(text)).toEqual(['DateTest.reads@9']);
  });

  it('follows a measured start that a class or the file declares', () => {
    const text = `${HEAD}val loaded = Instant.now()

class SinceTest {
    private val started = Instant.now()

    @Test
    fun measures() {
        check(Duration.between(started, later))
        check(Duration.between(loaded, later))
    }
}
`;

    expect(reads(text)).toEqual([]);
  });

  it('leaves a value that fills a fixture inside a test lambda', () => {
    const text = `${HEAD}class OrderSpec : StringSpec({
    "keeps the order" {
        val order = Order(createdAt = Instant.now())
        repository.save(order)
    }
})
`;

    expect(reads(text)).toEqual([]);
  });
});

describe('a clock read in a fixture that a wrapper fills', () => {
  it('judges a wrapper that is followed by another call', () => {
    const text = `${HEAD}class FixtureTest {
    private lateinit var order: Order

    @BeforeEach
    fun fill() {
        transactionally { order = Order(Instant.now()) }.also { flush() }
    }
}
`;

    expect(reads(text)).toEqual([]);
  });
});
