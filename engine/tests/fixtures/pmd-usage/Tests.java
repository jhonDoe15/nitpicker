package a.tests;

import static org.junit.Assert.*;
import org.junit.Assert;
import org.junit.Test;
import org.junit.jupiter.api.Assertions;
import org.hamcrest.MatcherAssert;

public class Tests {
    @Test public void one() { assertEquals(1, 2); }
    @Test public void two() { assertEquals(1, 2); assertTrue(true); }
    @Test public void three() { assertTrue("m", true); check(); verifyAll(); fail(); failWith(); abc(); }
    @Test public void extra() { abc(); def(); }
    @Test public void lam() { Runnable r = () -> { assertTrue(true); assertTrue(true); }; assertTrue(true); }
    @Test void notPublic() { assertTrue(true); assertTrue(true); }
    @org.junit.jupiter.api.Test void five() { Assertions.assertTrue(true); Assertions.assertTrue(true, "m"); Assertions.assertEquals(1, 1, "m"); Assertions.assertEquals(1.0, 1.0, 0.1); Assertions.assertEquals(1f, 1f, 0.1f); Assertions.assertAll(() -> assertTrue(true)); }
    void none() { assertTrue(true); assertTrue(true); }
    @Test public void messages() {
        assertEquals("m", 1, 2); assertEquals(1.0, 2.0, 0.1); assertEquals("m", 1.0, 2.0, 0.1); assertEquals(1f, 2f, 1f); assertEquals("a", "b"); assertEquals("a", "b", "c");
        assertFalse(true); assertFalse("m", true); assertSame(null, null); assertNotSame(null, null); assertNull(null); assertNotNull(null); assertNull("m", null);
        assertArrayEquals(new int[0], new int[0]); assertArrayEquals(new double[0], new double[0], 0.1); assertArrayEquals("m", new int[0], new int[0]);
        assertThat(1, null); MatcherAssert.assertThat(1, null); MatcherAssert.assertThat("m", 1, null); MatcherAssert.assertThat("m", true); Assert.fail(); fail("m"); Assert.assertTrue(true);
        Mine.assertTrue(true); this.assertTrue(true); Assertions.assertNotEquals(1, 2); Assertions.fail(); assertEquals(1, missing); Assert.assertEquals(missing(), missing());
    }
    void assertOther(int a) { }
    void check() { } void verifyAll() { } void failWith() { } void abc() { } void def() { }
    static class Mine { static void assertTrue(boolean b) { } static void fail() { } }
}
class Three extends junit.framework.TestCase {
    public void testA() { assertTrue(true); assertEquals(1, 1); assertEquals("a", "b"); assertEquals("m", "a", "b"); fail(); assertEquals(1.0, 1.0, 1.0); assertEquals(1f, 1f, 1f); assertEquals('a', 'b'); }
    public void testB() { junit.framework.Assert.assertTrue(true); super.assertTrue(true); }
    void helper() { assertNull(null); }
}
class Ng {
    @org.testng.annotations.Test void a() { org.testng.Assert.assertTrue(true); org.testng.Assert.assertTrue(true, "m"); org.testng.Assert.assertEquals(1, 2); org.testng.Assert.assertEquals("a", "b", "m"); org.testng.Assert.fail(); }
}
class MyAssert extends junit.framework.Assert { static void assertOwn(int a) { } void t() { assertOwn(1); assertTrue(true); } }
