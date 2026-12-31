package a.buf;

class Buf {
    static final int SIZE = 4;
    static final String TEXT = "abcdefghijklmnopqrstuvwxyz";
    StringBuilder field = new StringBuilder(2);
    void a(int p, String q, StringBuffer par) {
        StringBuilder a = new StringBuilder(); a.append("aaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        StringBuffer b = new StringBuffer(); b.append("aaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        StringBuilder c = new StringBuilder(5); c.append("aaa").append("aaa");
        StringBuilder d = new StringBuilder(50); d.append("aaa").append("aaa");
        StringBuilder e = new StringBuilder("aaa"); e.append("aaaaaaaaaaaaaaaaa");
        StringBuilder f = new StringBuilder(q); f.append("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        StringBuilder g = new StringBuilder(p); g.append("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        StringBuilder h = new StringBuilder(SIZE); h.append("aaaaaaaa"); h.append(TEXT);
        StringBuilder i = new StringBuilder(SIZE * 2 + 1).append("aaaaaaaaaaaaaaaaaaaa"); i.append(1);
        StringBuilder j = new StringBuilder(1); j.append(123).append(1.5).append('c').append((char) 65).append(true).append(1.50f).append(0x10).append(10L).append(null);
        StringBuilder k = new StringBuilder(3); if (p > 1) k.append("aa"); else k.append("aaaa");
        StringBuilder l = new StringBuilder(3); if (p > 1) { k.append("aa"); l.append("a"); } else if (p > 2) { l.append("aaaa"); } else { l.append("aaaaa"); }
        StringBuilder m = new StringBuilder(3); switch (p) { case 1: m.append("aaaa"); break; case 2: m.append("aaaaaa"); break; default: }
        StringBuilder n = new StringBuilder(3); switch (p) { case 1 -> m.append("aaaa"); default -> n.append("aaaaaa"); }
        StringBuilder o = new StringBuilder(3); o.setLength(10); o.append("a");
        StringBuilder r = new StringBuilder(30); r.setLength(10); r.append("a");
        StringBuilder s = new StringBuilder(3); s.ensureCapacity(10); s.append("aaaaaaaaaaaaaa");
        StringBuilder t = new StringBuilder(30); t.ensureCapacity(10); t.append("aaaaaaaaaaaaaa");
        StringBuilder u = new StringBuilder(3); u.append("aaaa"); u = new StringBuilder(4); u.append("aaaaa");
        StringBuilder v = null; v = new StringBuilder(4); v.append("aaaaa");
        StringBuilder w = new StringBuilder(4); w.append(q.concat("aaaaaaaaaa")); w.append("a" + "b" + q + "ccc");
        StringBuilder x = new StringBuilder('a'); x.append("aaaaaaaaaaaaaaaaaaaaaaaaaa");
        StringBuilder y = new StringBuilder(TEXT); y.append("aaaaaaaaaaaaaaaaaaaaaaaaaa");
        StringBuilder z = new StringBuilder("a" + "b"); z.append("aaaaaaaaaaaaaaaaaaaaaaaaaa");
        par.append("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"); par.ensureCapacity(3); par.append("aaaaaaa");
        field.append("aaaaaaaaaaaaaaaaaaaa"); this.field.append("aaa");
        var ab = new StringBuilder(2); ab.append("aaaaaa");
        StringBuilder ac = new StringBuilder(2), ad = new StringBuilder(1); ac.append("aaaaaa"); ad.append("aa");
        StringBuilder ae = new StringBuilder(2); Runnable run = () -> ae.append("aaaaaa"); for (;;) { ae.append("a"); }
    }
    void b(int p) {
        StringBuilder a = new StringBuilder(2); if (p > 1) { Runnable run = () -> a.append("aaaaaa"); } else { a.append("a"); }
        StringBuilder b = new StringBuilder(2); if (b.append("aaaaa").length() > 1) { b.append("aa"); }
        StringBuilder c = new StringBuilder(2); c.append("aaaaa").toString().trim(); c.append("\n\t\u0041").append("""
            text block
              more
            """);
        StringBuilder d = new StringBuilder(2).append("aaaaa"); d = d.append("aaaa"); d = null;
        StringBuilder e = new StringBuilder(2); e.append(new String("aaaaa")); e.append(new int[] { 1, 2, 3 }.length).append(-5).append(1e10);
        StringBuilder f; f = new StringBuilder(1); f.append("abc"); foo(f.append("abc")); f.insert(0, "aaaaaa");
        StringBuilder g = new StringBuilder(4); if (p > 1) { if (p > 2) { g.append("aaa"); } else { g.append("bbb"); } g.append("ccc"); } g.append("d");
        StringBuilder h = new StringBuilder(4); switch (p) { case 1: if (p > 2) h.append("aaaaa"); h.append("eeeeeeeee"); }
        StringBuilder i = new StringBuilder(4); int q = switch (p) { case 1 -> { i.append("aaaaaa"); yield 1; } default -> 1; };
        StringBuilder j = p > 1 ? new StringBuilder(2) : null; j.append("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        StringBuilder k = new StringBuilder(); k.append("aaaaaaaaaaaaaaaaaaaaa"); k.setLength(0); k.append("aaa"); k.setLength(p);
        StringBuilder l = new StringBuilder(2); l.append((char) 1).append((int) 'a').append((char) ('a' + 1)).append("a", 0, 1).append(1_000).append(0b11).append(1.0e-5).append(1f);
        StringBuilder m = new StringBuilder(-1); m.append("aaa");
    }
    void foo(StringBuilder b) { b.append("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"); }
}
