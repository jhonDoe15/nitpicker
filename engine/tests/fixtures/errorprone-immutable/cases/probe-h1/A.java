import com.google.errorprone.annotations.*;
@Immutable interface I { }
@SuppressWarnings("Immu" + "table") class A1 implements I { int x; }
@SuppressWarnings(value = {"Immutable"}) class A2 implements I { int x; }
class B { static final String N = "Immutable"; @SuppressWarnings(N) class A3 implements I { int x; } }
@SuppressWarnings({"a", B.N}) class A4 implements I { int x; }
@java.lang.SuppressWarnings("Immutable") class A5 implements I { int x; }
@SuppressWarnings("all") class A6 implements I { int x; }
@SuppressWarnings("ImmutableEnumChecker") class A7 implements I { int x; }
@SuppressWarnings("Immutable ") class A8 implements I { int x; }
@SuppressWarnings("  Immutable") class A9 implements I { int x; }
@Deprecated @SuppressWarnings("Immutable") class A10 implements I { int x; }
