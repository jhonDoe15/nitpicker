package m1;
public class Base { int pk; public int pu; protected int pr; private int pi; static int st; final int fi = 1; static final int SF = 1; protected Object ob; volatile int vo; transient int tr; protected String str; protected int[] arr; protected java.util.List<String> li; public static final String C = "a"; protected int unused; protected final Object fo; protected static Object so; protected Base() { fo = new Object(); }
 int u() { return pk + pu + pr + pi + st + fi + SF + vo + tr + unused; } Object v() { return ob + str + arr + li + fo + so; } }
