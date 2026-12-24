import { SHARED_STATE_RULE } from '../../../../../catalog/kotlin/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import { flagsFor, rulesOf } from '../../test-support/sources.mts';

function shared(text: string, flags?: unknown): string[] {
  return rulesOf(text, SHARED_STATE_RULE, flags);
}

const JUNIT = `package demo

import java.util.concurrent.atomic.AtomicInteger
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.BeforeAll
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestInstance

`;

const KOTEST = `package demo

import io.kotest.core.spec.IsolationMode
import io.kotest.core.spec.style.FunSpec
import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

`;

const RESET_BY_HOOKS = `${JUNIT}class ResetTest {
    @BeforeEach
    fun reset() {
        calls = 0
        counter.set(0)
        prepare()
    }

    @AfterEach
    fun clean() = seen.clear()

    private fun prepare() {
        totals.clear()
    }

    @Test
    fun writes() {
        calls++
        seen.add("a")
        counter.incrementAndGet()
        totals["a"] = 1
    }

    companion object {
        private var calls = 0
        private val seen = mutableListOf<String>()
        private val counter = AtomicInteger()
        private val totals = HashMap<String, Int>()
    }
}
`;

const HIDDEN_BY_MEMBERS = `${JUNIT}var counter = 0

class HiddenTest(private var total: Int = 0) {
    private var counter = 0

    @Test
    fun counts() {
        counter++
        total++
    }
}
`;

const INSTANCE_STATE = `${JUNIT}import io.mockk.impl.annotations.MockK

class PlainTest {
    private val seen = mutableListOf<String>()
    private var count = 0

    @Test
    fun writes() {
        seen.add("a")
        count++
        Mocks.recorded.add("b")
    }

    companion object {
        @MockK
        lateinit var repository: MutableList<String>
    }

    @Test
    fun usesTheMock() {
        repository.add("x")
    }
}
`;

describe('Kotlin state that the tests of a class share', () => {
  it('reports writes from tests to companion, top-level and per-class state', () => {
    const text = `${JUNIT}var hits = 0

class OrderTest {
    @Test
    fun counts() {
        calls++
        seen.add("a")
        totals["a"] = 1
        OrderTest.calls += 2
        Companion.seen += "b"
        hits = 3
        record("c")
    }

    @Test
    fun readsOnly() {
        val calls = mutableListOf<String>()
        calls.add("x")
        check(seen.size >= 0 && FIXED.isNotEmpty() && loaded.isNotEmpty())
        mine.add("y")
        named(calls = 1)
    }

    private fun record(value: String) {
        seen.add(value)
    }

    private fun named(calls: Int) = calls

    private val mine = mutableListOf<String>()

    companion object {
        private var calls = 0
        private val seen = mutableListOf<String>()
        private val totals = mutableMapOf<String, Int>()
        private val FIXED = listOf("a")
        private val loaded = mutableListOf<String>()

        @JvmStatic
        @BeforeAll
        fun loadOnce() {
            loaded.add("x")
        }
    }
}

@TestInstance(TestInstance.Lifecycle.PER_CLASS)
class SingleTest {
    private val seen = ArrayList<String>()
    private var fresh = mutableListOf<String>()
    private var count = 0

    @BeforeEach
    fun start() {
        fresh = mutableListOf()
        seen.add("default")
    }

    @Test
    fun writes() {
        this.count++
        fresh.add("x")
    }
}
`;

    expect(shared(text)).toEqual([
      'OrderTest.counts@15',
      'OrderTest.counts@16',
      'OrderTest.counts@17',
      'OrderTest.counts@18',
      'OrderTest.counts@19',
      'OrderTest.counts@20',
      'OrderTest.record@34',
      'SingleTest.start@65',
      'SingleTest.writes@70',
    ]);
  });

  it('reports a var of a Kotest spec in the default single-instance mode', () => {
    const text = `${KOTEST}class CartSpec : FunSpec({
    var total = 0
    val items = mutableListOf<String>()
    val fixed = listOf("a")
    var fresh = mutableListOf<String>()

    beforeTest { fresh = mutableListOf() }

    test("adds") {
        total += 2
        items.add("x")
        fresh.add("y")
        fixed.size shouldBe 1
    }

    context("nested") {
        items.add("set up once")
        test("counts") {
            total++
        }
    }
})

class IsolatedSpec : StringSpec() {
    override fun isolationMode() = IsolationMode.InstancePerLeaf

    private var total = 0

    init {
        "adds" {
            total += 2
        }
    }
}
`;

    expect(shared(text)).toEqual([
      'CartSpec > adds@17',
      'CartSpec > adds@18',
      'CartSpec > nested > counts@26',
    ]);
  });

  it('follows a project-wide isolation mode in the Kotest project config', () => {
    const spec = `${KOTEST}class CartSpec : FunSpec({
    var total = 0

    test("adds") {
        total += 2
    }
})
`;
    const config = `package demo

import io.kotest.core.config.AbstractProjectConfig
import io.kotest.core.spec.IsolationMode

object ProjectConfig : AbstractProjectConfig() {
    override val isolationMode = IsolationMode.InstancePerLeaf
}
`;

    expect(shared(spec)).toEqual(['CartSpec > adds@12']);
    expect(shared(spec, flagsFor([spec, config]))).toEqual([]);
  });

  it.each([
    ['state that a per-test hook assigns or clears', RESET_BY_HOOKS],
    ['a top-level var that a class property of the same name hides', HIDDEN_BY_MEMBERS],
    ['instance state of a JUnit class and annotated properties', INSTANCE_STATE],
  ])('leaves %s alone', (_name, text) => {
    expect(shared(text)).toEqual([]);
  });
});

describe('Kotlin shared state at the edges of a declaration', () => {
  it('reports a helper write once when two tests call it', () => {
    const text = `${JUNIT}@TestInstance(TestInstance.Lifecycle.PER_CLASS)
class TwiceTest {
    private var calls = 0

    @Test
    fun first() = bump()

    @Test
    fun second() = bump()

    private fun bump() {
        calls++
    }
}

@TestInstance(TestInstance.Lifecycle.PER_CLASS)
class UntestedFixture {
    private var calls = 0
}
`;

    expect(shared(text)).toEqual(['TwiceTest.bump@21']);
  });

  it('counts a prefix step and leaves a qualified write to a file property alone', () => {
    const text = `${JUNIT}private var total = 0

class StepTest {
    @Test
    fun steps() {
        ++total
    }

    @Test
    fun qualified() {
        other.total = 2
    }
}
`;

    expect(shared(text)).toEqual(['StepTest.steps@15']);
  });

  it('takes a hook that a spec overrides as a reset', () => {
    const text = `${KOTEST}class OverrideSpec : StringSpec() {
    private var calls = 0

    override suspend fun beforeTest(testCase: TestCase) {
        calls = 0
    }

    init {
        "writes" { calls++ }
    }
}

class AnnotatedSpec : AnnotationSpec() {
    private var calls = 0

    @Test
    fun writes() {
        calls++
    }
}
`;

    expect(shared(text)).toEqual(['AnnotatedSpec.writes@25']);
  });

  it('reads a companion object outside any class as shared by the whole file', () => {
    const text = `${JUNIT}companion object {
    var calls = 0
}

class LooseTest {
    @Test
    fun writes() {
        calls++
    }
}
`;

    expect(shared(text)).toEqual(['LooseTest.writes@17']);
  });
});

describe('writes that a holder claims only one way', () => {
  it('leaves a top-level property written through this', () => {
    const text = `${JUNIT}private val items = mutableListOf<String>()

class QualifiedTest {
    @Test
    fun writes() {
        this.items.add("a")
    }
}
`;

    expect(shared(text)).toEqual([]);
  });

  it('reports a write once when a nested class declares the property again', () => {
    const text = `${JUNIT}@TestInstance(TestInstance.Lifecycle.PER_CLASS)
class OuterTest {
    private val items = mutableListOf<String>()

    @Nested
    @TestInstance(TestInstance.Lifecycle.PER_CLASS)
    inner class InnerTest {
        private val items = mutableListOf<String>()

        @Test
        fun writes() {
            items.add("b")
        }
    }
}
`;

    expect(shared(text)).toEqual(['OuterTest.InnerTest.writes@21']);
  });
});
