package s;

public class Folds {
    enum E { A, B }
    public static class R1 { int a; E e; public boolean equals(Object o) { switch (e) { case A: return false; default: return false; } } }
    public static class R2 { int a; String s; public boolean equals(Object o) { switch (s) { case "x": return false; default: return false; } } }
    public static class R3 { int a; public boolean equals(Object o) { switch (a) { case 1 -> { return false; } default -> { return false; } } } }
    public static class R4 { int a; public boolean equals(Object o) { switch (a) { case 1 -> a = 2; default -> a = 3; } return false; } }
    public static class R5 { int a; public boolean equals(Object o) { switch (a) { case 1 -> throw new IllegalStateException(); default -> a = 3; } return false; } }
    public static class R6 { int a; public boolean equals(Object o) { switch (a) { case 1: a = 2; default: a = 3; } return false; } }
    public static class R7 { int a; public boolean equals(Object o) { switch (a) { case 1: return false; } return false; } }
    public static class R8 { int a; public boolean equals(Object o) { try { return false; } catch (IllegalStateException e) { a = 1; } catch (RuntimeException e) { return false; } return false; } }
    public static class R9 { int a; public boolean equals(Object o) { try { return false; } catch (IllegalStateException e) { return false; } catch (RuntimeException e) { a = 1; } return false; } }
    public static class R10 { int a; public boolean equals(Object o) { do { a = 1; break; } while (false); return false; } }
    public static class R11 { int a; public boolean equals(Object o) { for (;;) { a = 1; break; } return false; } }
    public static class R12 { int a; public boolean equals(Object o) { x: for (;;) { for (;;) { break x; } } return false; } }
    public static class R13 { int a; public boolean equals(Object o) { return o == this ? true : true; } }
    public static class R14 { int a; public boolean equals(Object o) { if (this == o) return false; else return false; } }
    public static class R15 { int a; public boolean equals(Object o) { int y = switch (a) { default -> { yield 2; } }; return false; } }
    public static class R16 { int a; public boolean equals(Object o) { throw new IllegalStateException(); } }
    public static class R17 { int a; public boolean equals(Object o) { while (true) { if (a > 0) return false; } } }
    public static class R18 { int a; public boolean equals(Object o) { boolean x = true ? false : true; return false; } }
    public static class R19 { int a; public boolean equals(Object o) { try { a = 1; return false; } catch (RuntimeException e) { throw e; } } }
    public static class R20 { int a; public boolean equals(Object o) { return switch (a) { case 1 -> false; default -> false; }; } }
    public static class S1 { int a; public boolean equals(Object o) { switch (a) { case 1: return false; default: return false; } } }
    public static class S2 { int a; public boolean equals(Object o) { switch (a) { case 1: a = 2; break; default: } return false; } }
    public static class S3 { int a; public boolean equals(Object o) { switch (a) { case 1: a = 2; return false; default: return false; } } }
    public static class S4 { int a; public boolean equals(Object o) { if (o == null) return false; return false; } }
    public static class S5 { int a; public boolean equals(Object o) { if (o == null) { a = 1; return false; } return false; } }
    public static class S6 { int a; public boolean equals(Object o) { if (o == null) { a = 1; } return false; } }
    public static class S7 { int a; public boolean equals(Object o) { if (o == null) { a = 1; } else { a = 2; } return false; } }
    public static class S8 { int a; public boolean equals(Object o) { while (true) { return false; } } }
    public static class S9 { int a; public boolean equals(Object o) { while (true) { a = 1; return false; } } }
    public static class S10 { int a; public boolean equals(Object o) { try { return false; } finally { } } }
    public static class S11 { int a; public boolean equals(Object o) { try { a = 1; } catch (RuntimeException e) { a = 2; } return false; } }
    public static class S12 { int a; public boolean equals(Object o) { try { return false; } catch (RuntimeException e) { return false; } } }
    public static class S13 { int a; public boolean equals(Object o) { return a == 1 ? false : false; } }
    public static class S14 { int a; public boolean equals(Object o) { boolean b = false; return b; } }
    public static class S15 { int a; public boolean equals(Object o) { final boolean b = false; return b; } }
    public static class S16 { int a; public boolean equals(Object o) { if (o == null) return false; else return false; } }
    public static class S17 { int a; public boolean equals(Object o) { synchronized (this) { return false; } } }
    public static class S18 { int a; public boolean equals(Object o) { for (int i = 0; i < 3; i++) { if (i == a) return false; } return false; } }
    public static class S19 { int a; public boolean equals(Object o) { do { a++; } while (a < 3); return false; } }
    public static class S20 { int a; public boolean equals(Object o) { if (o == null) { throw new IllegalStateException(); } return false; } }
    public static class S21 { int a; public boolean equals(Object o) { return o == null && false; } }
    public static class S22 { int a; public boolean equals(Object o) { int x = a > 0 ? 1 : 2; a = x; return false; } }
    public static class S23 { int a; public boolean equals(Object o) { assert a > 0; return false; } }
    public static class S24 { int a; public boolean equals(Object o) { if (a > 0) a = 1; return false; } }
    public static class S25 { int a; public boolean equals(Object o) { if (a > 0) return false; a = 1; return false; } }
    public static class K1 { int a; public boolean equals(Object o) { try { return false; } catch (RuntimeException e) { return true; } } }
    public static class K2 { int a; public boolean equals(Object o) { try { return false; } catch (RuntimeException e) { if (a > 0) a = 1; } return false; } }
    public static class K3 { int a; public boolean equals(Object o) { try { a = 1; } finally { } return false; } }
    public static class K4 { int a; public boolean equals(Object o) { try { a = 1; return false; } catch (RuntimeException e) { return a > 1; } } }
    public static class K5 { int a; public boolean equals(Object o) { try { return false; } catch (IllegalStateException e) { a = 1; } catch (RuntimeException e) { a = 2; } return false; } }
    public static class K6 { int a; public boolean equals(Object o) { try { return false; } finally { a = 1; } } }
    public static class K7 { int a; public boolean equals(Object o) { try { try { return false; } catch (IllegalStateException e) { a = 1; } } catch (RuntimeException e) { a = 2; } return false; } }
    public static class K8 { int a; public boolean equals(Object o) { x: { y: { break x; } } return false; } }
    public static class K9 { int a; public boolean equals(Object o) { x: for (;;) { for (;;) { a = 1; break x; } } return false; } }
}
