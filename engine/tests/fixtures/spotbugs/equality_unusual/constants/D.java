package constants;
class D { int a; String s; Object x;
  boolean go(Object o) { return o.hashCode() == 3; }
}
class A1 extends D { public boolean equals(Object o) { try { return go(o); } catch (RuntimeException e) { return false; } } }
class A2 extends D { public boolean equals(Object o) { switch (a) { case 1: return go(o); default: return false; } } }
class A3 extends D { public boolean equals(Object o) { switch (a) { case 1: return false; default: return go(o); } } }
class A4 extends D { public boolean equals(Object o) { switch (a) { case 1: return false; case 2: return true; default: return false; } } }
class A5 extends D { public boolean equals(Object o) { switch (a) { case 1: return false; } return true; } }
class A6 extends D { public boolean equals(Object o) { switch (a) { case 1: return false; case 2: a = 1; break; } return true; } }
class A7 extends D { public boolean equals(Object o) { try { return true; } catch (RuntimeException e) { a = 3; } return false; } }
class A8 extends D { public boolean equals(Object o) { try { return go(o); } catch (RuntimeException e) { a = 3; } return false; } }
class A9 extends D { public boolean equals(Object o) { return switch (o) { case String s -> true; default -> false; }; } }
class B1 extends D { public boolean equals(Object o) { switch (o) { case String s when s.isEmpty(): return true; default: return false; } } }
class B2 extends D { public boolean equals(Object o) { switch (o) { case null: return true; default: return false; } } }
class B3 extends D { public boolean equals(Object o) { try { return s.equals(o); } catch (RuntimeException e) { return false; } } }
class B4 extends D { public boolean equals(Object o) { try { return a == ((D) o).a; } catch (RuntimeException e) { return false; } } }
class B5 extends D { public boolean equals(Object o) { try { return x.equals(((D) o).x); } catch (ClassCastException e) { return false; } } }
class B6 extends D { public boolean equals(Object o) { try { D d = (D) o; return d.s.equals(s); } catch (ClassCastException | NullPointerException e) { return false; } } }
class B7 extends D { public boolean equals(Object o) { switch (o) { case String s: return false; default: return false; } } }
class B8 extends D { public boolean equals(Object o) { try { go(o); return true; } catch (RuntimeException e) { return false; } finally { a = 1; } } }
class B9 extends D { public boolean equals(Object o) { try { return false; } catch (IllegalStateException e) { a = 1; } catch (RuntimeException e) { return true; } return false; } }
class C1 extends D { public boolean equals(Object o) { try { return go(o); } catch (IllegalStateException e) { a = 1; } catch (RuntimeException e) { return true; } return false; } }
class C2 extends D { public boolean equals(Object o) { if (a > 1) return true; return false; } }
class C4 extends D { boolean f; public boolean equals(Object o) { return f; } }
class C5 extends D { public boolean equals(Object o) { switch (a) { case 1: return go(o); } return false; } }
class C6 extends D { public boolean equals(Object o) { switch (a) { case 1: return o == null; } return false; } }
class C7 extends D { public boolean equals(Object o) { try { return super.equals(o); } catch (RuntimeException e) { return false; } } }
