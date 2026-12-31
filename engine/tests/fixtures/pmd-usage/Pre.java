package a.pre;

import java.util.*;

class Pre {
    int f;
    static int sf;
    List<String> list;
    int a(int p) { int x = 1; if (p > 1) return 2; return x; }
    int b(int p) { int x = p; if (p > 1) return 2; return x; }
    int c(int p) { int x = p; p++; if (p > 1) return 2; return x; }
    int d(int p) { int x = f; f++; if (p > 1) return 2; return x; }
    int e(int p) { int x = 1; f++; if (p > 1) return 2; return x; }
    int f(int p) { int x = calc(); if (p > 1) return 2; return x; }
    int g(int p) { int x = list.size(); if (p > 1) return 2; return x; }
    int h(int p) { long x = System.nanoTime(); if (p > 1) return 2; return (int) x; }
    int i(int p) { int x; if (p > 1) return 2; x = 1; return x; }
    int j(int p) { int x = 1; return 2; }
    int k(int p) { int x = 1; Runnable r = () -> { return; }; return x; }
    int l(int p) { int x = 1; if (p > 1) throw new RuntimeException(); return x; }
    int m(int p) { int x = 1, y = 2; if (p > 1) return y; return x; }
    int n(int p) { Object x = new Object(); if (p > 1) return 2; return x.hashCode(); }
    int o(int p) { int x = getF(); if (p > 1) return 2; return x; }
    int q(int p) { int x = p; calc(); if (p > 1) return 2; return x; }
    int r(int p) { int x = p; list.get(1); if (p > 1) return 2; return x; }
    int s(int p) { int x = p; if (p > 1) throw new RuntimeException(calc() + ""); return x; }
    int t(int p) { for (int i = 0; ; ) { if (p > 1) return 2; if (i > 2) break; } return 1; }
    int u(int p) { for (String s : list) { if (p > 1) return 2; s.trim(); } return 1; }
    int v(int[] p) { int x = p[0]; p[0] = 1; if (p.length > 1) return 2; return x; }
    int w(int p) { String x = "a" + p; String y = "a".concat("b"); if (p > 1) return 2; return (x + y).length(); }
    int x(int p) { int x = 1; { return x; } }
    int y(int p) { int x = 1; Object o = new Object() { int q() { return x; } }; if (p > 1) return 2; return 1; }
    int z(int p) { int x = 1; class L { int q() { return 1; } } if (p > 1) return 2; return x; }
    int aa(int p) { int x = 1; Object o = (p > 1) ? null : new Object() { int q() { return 1; } }; switch (p) { case 1: return 2; } return x; }
    int ab(int p) { switch (p) { case 1: int x = 1; if (p > 1) return 2; return x; default: return 1; } }
    int ac(int p) { try (AutoCloseable c = null) { if (p > 1) return 2; c.close(); } catch (Exception e) { } return 1; }
    int ad(int p) { int x = this.f; this.f = 2; if (p > 1) return 2; return x; }
    int ae(int p) { int x = this.f; int q = 1; q++; q = 2; if (p > 1) return 2; return x + q; }
    int af(int p) { int x = this.f; sf = 2; if (p > 1) return 2; return x; }
    int ag(int p) { int x = list.hashCode() + (p = 2); if (p > 1) return 2; return x; }
    int ah(int p) { int x = list.stream().map(q -> q + new Object()).count() > 1 ? 1 : 2; if (p > 1) return 2; return x; }
    int ai(int p) { int x = "a".compareTo("b") + Integer.valueOf(1).compareTo(2) + list.iterator().hashCode(); if (p > 1) return 2; return x; }
    int aj(int p) { int x = unknown.size(); if (p > 1) return 2; return x; }
    int ak(int p) { Object x = list.equals(null) ? new int[1] : new int[] { 1 }; if (p > 1) return 2; return x.hashCode(); }
    int al(int p) { int x = -p + ~p; int y = p; if (p > 1) return 2; return x + y; }
    int am(int p) { final var x = new HashMap<String, String>().get("a"); if (p > 1) return 2; return x.length(); }
    int an(int p) { Map<String, String> m = null; String x = m.get("a"); m = null; if (p > 1) return 2; return x.length(); }
    int ao(int p) { int x = 1; while (p > 1) { return 2; } return x; }
    int ap(int p) { int x = 1; synchronized (this) { if (p > 1) return 2; } return x; }
    int aq(int p) { int x = 1; int y = switch (p) { case 1 -> { throw new RuntimeException(); } default -> 2; }; return x + y; }
    Object ar(int p) { Runnable r = () -> calc(); if (p > 1) return 2; return r; }
    Object as(int p) { int x = 1; yielding: { if (p > 1) return 2; } return x; }
    int calc() { return f++; }
    int getF() { return f; }
}
