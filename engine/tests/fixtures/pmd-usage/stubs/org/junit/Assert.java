package org.junit;

public class Assert {
    public static void assertTrue(boolean a0) {}

    public static void assertTrue(String a0, boolean a1) {}

    public static void assertFalse(boolean a0) {}

    public static void assertFalse(String a0, boolean a1) {}

    public static <T> void assertThat(T a, org.hamcrest.Matcher<? super T> b) {}

    public static void assertNull(Object a0) {}

    public static void assertNull(String a0, Object a1) {}

    public static void assertNotNull(Object a0) {}

    public static void assertNotNull(String a0, Object a1) {}

    public static void assertSame(Object a0, Object a1) {}

    public static void assertSame(String a0, Object a1, Object a2) {}

    public static void assertNotSame(Object a0, Object a1) {}

    public static void assertNotSame(String a0, Object a1, Object a2) {}

    public static void assertNotEquals(Object a0, Object a1) {}

    public static void assertNotEquals(String a0, Object a1, Object a2) {}

    public static void assertEquals(Object a0, Object a1) {}

    public static void assertEquals(String a0, Object a1, Object a2) {}

    public static void assertEquals(long a0, long a1) {}

    public static void assertEquals(String a0, long a1, long a2) {}

    public static void assertEquals(int a0, int a1) {}

    public static void assertEquals(String a0, int a1, int a2) {}

    public static void assertEquals(double a0, double a1, double a2) {}

    public static void assertEquals(String a0, double a1, double a2, double a3) {}

    public static void assertEquals(float a0, float a1, float a2) {}

    public static void assertEquals(String a0, float a1, float a2, float a3) {}

    public static void assertArrayEquals(int[] a0, int[] a1) {}

    public static void assertArrayEquals(String a0, int[] a1, int[] a2) {}

    public static void assertArrayEquals(double[] a0, double[] a1, double a2) {}

    public static void fail() {}

    public static void fail(String a0) {}

}
