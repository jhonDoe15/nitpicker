package assertions;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.assertj.core.api.Assertions;
import org.junit.jupiter.api.Test;

class GuardedAssertionTest {
    record Result(int count, String state, List<String> items) {}

    private final Result kept = run();

    private Result run() {
        return new Result(3, "done", List.of("a"));
    }

    @Test
    void guardThenExactJunit() {
        Result r = run();
        assertNotNull(r);
        assertEquals(3, r.count());
        assertEquals("done", r.state());
    }

    @Test
    void guardThenExactAssertj() {
        Result r = run();
        Assertions.assertThat(r).isNotNull();
        Assertions.assertThat(r.state()).isEqualTo("done");
    }

    @Test
    void notEmptyThenExactContents() {
        List<String> items = run().items();
        assertFalse(items.isEmpty());
        Assertions.assertThat(items).isNotEmpty();
        Assertions.assertThat(items).containsExactly("a");
    }

    @Test
    void derivedEqualityIsExact() {
        Result r = run();
        assertNotNull(r);
        assertTrue(r.state().equals("done"));
    }

    @Test
    void guardFollowedOnlyByWeakCheck() {
        Result r = run();
        assertNotNull(r);
        assertTrue(r.count() >= 1);
    }

    @Test
    void exactCheckOnAnotherValue() {
        Result r = run();
        Result other = run();
        assertNotNull(r);
        assertEquals(3, other.count());
    }

    @Test
    void exactCheckBeforeTheGuard() {
        Result r = run();
        assertEquals(3, r.count());
        assertNotNull(r);
    }

    @Test
    void guardOnACallResult() {
        assertNotNull(run());
        assertEquals(3, run().count());
    }

    @Test
    void lastWordOnTheValue() {
        Result r = run();
        Assertions.assertThat(r).isNotNull();
    }

    @Test
    void describedGuardThenExact() {
        Result r = run();
        Assertions.assertThat(r).as("result").isNotNull();
        Assertions.assertThat(r.state()).isEqualTo("done");
    }

    @Test
    void valueNamedOnlyInTheMessage() {
        Result r = run();
        Result other = run();
        assertNotNull(r);
        assertEquals(3, other.count(), "after " + r);
    }

    @Test
    void exactCheckInAnotherBranch() {
        Result r = run();
        if (r.count() > 2) {
            assertNotNull(r);
        } else {
            assertEquals(3, r.count());
        }
    }

    @Test
    void sameNameInALambda() {
        assertNotNull(kept);
        List.of(run()).forEach(kept -> assertEquals(3, kept.count()));
    }
}
