package p;
import java.util.*;
class A { static org.slf4j.Logger l;
static final String[] C = {"a", "b"}; static String[] D = {"a"}; static volatile String[] V = new String[0]; static String s1 = ""; static String s2 = ""; static String s3; static final String s4 = lib(); static native String lib(); static String s5 = "x"; static final List<String> L = Arrays.asList("a"); static final List<String> M = new ArrayList<>(); static final Map<Integer, String> P = new HashMap<>(); static { P.put(1, "a"); }
static final String[] E; static { E = new String[] {"a"}; } static String[] W = new String[0]; static String s6; static { s6 = "a"; } static final Object O = new Object(); static final StringBuilder SB = new StringBuilder("a");
static final String s7; static { s7 = "a".trim(); }
static final Set<String> HS = new HashSet<>(); static { HS.add("a"); }
void a() { for (String x : C) l.info(x); }
void b() { l.info(C[0]); }
void c() { l.info("{}", C); }
void d() { l.info(Arrays.toString(C)); }
void e() { l.info("{}", Arrays.asList(C)); }
void f() { for (String x : D) l.info(x); }
void g() { l.info(s1); }
void h() { s2 = lib(); }
void i() { l.info(s2); }
void j() { l.info(s3); }
void k() { l.info(s4); }
void m() { l.info(s5); }
void n() { for (String x : L) l.info(x); }
void o() { l.info("{}", L); }
void p() { l.info("{}", M); }
void q() { l.info(P.get(1)); }
void r() { l.info(L.get(0)); }
void s() { for (String x : E) l.info(x); }
void t() { l.info(s6); }
void u() { l.info("{}", O); }
void v() { l.info(SB.toString()); }
void w() { l.info(s7); }
void x() { l.info("{}", HS); }
void y() { W = lib().split(","); }
void z() { l.info("{}", W); }
void aa() { l.info("{}", W[0]); }
void ab() { s1 = "b"; }
void ac() { V = lib() == null ? new String[0] : lib().split(","); l.info("{}", V); }
void ad() { l.info(V[0]); }
void ae() { l.info("{}", V.length); }
void af() { String[] x = C; l.info(x[0]); }
void ag() { String[] x = {"a"}; for (String y : x) l.info(y); }
void ah() { String[] x = {"a"}; l.info(x[0]); }
void ai() { for (String y : new String[] {"a"}) l.info(y); }
void aj() { for (String y : List.of("a")) l.info(y); }
void ak() { for (String y : Arrays.asList("a")) l.info(y); }
}
