import com.google.errorprone.annotations.*;
import java.util.*;
@Immutable interface I { }
class K { static final String NAME = "Immutable"; }
@SuppressWarnings(value = "Immutable") class A1 implements I { int x; }
@SuppressWarnings(K.NAME) class A2 implements I { int x; }
@SuppressWarnings({}) class A3 implements I { int x; }
@SuppressWarnings("Immutable") class Outer { class A4 implements I { int x; } Object o = new I() { int y; }; void m() { class L implements I { int z; } } }
class Outer2 { @SuppressWarnings("Immutable") void m() { class L implements I { int z; } Object o = new I() { int q; }; } void n() { class L2 implements I { int z; } } }
class Outer3 { @SuppressWarnings("Immutable") Object f = new I() { int q; }; @SuppressWarnings("Immutable") int g; Object h = new I() { int q; }; }
class Outer4 { void m(@SuppressWarnings("Immutable") int p) { class L implements I { int z; } } }
class Outer5 { void m() { @SuppressWarnings("Immutable") Object o = new I() { int z; }; @SuppressWarnings("Immutable") class L implements I { int z; } } }
class Outer6 { @SuppressWarnings("Immutable") Outer6() { new I() { int q; }; } }
class Outer7 { static { @SuppressWarnings("Immutable") int a = 0; } static { @SuppressWarnings("Immutable") Object o = new I() { int q; }; } }
@SuppressWarnings("unchecked") class A8 implements I { int x; }
@SuppressWarnings({"Immutable", "unchecked"}) enum A9 implements I { X; int y; }
class Outer10 { @SuppressWarnings("Immutable") enum E implements I { A { int z; }; int w;} @SuppressWarnings("Immutable") record R(List<String> l) implements I {} }
@SuppressWarnings("Immutable") interface Sup { }
class A11 implements Sup, I { int x; }
