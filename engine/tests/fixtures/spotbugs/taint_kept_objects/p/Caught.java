package p;
import java.util.*; import java.io.File;
class Caught { static org.slf4j.Logger l; static native String str(); static final String K = "k";
void a() { final String v = "a"; Runnable r = () -> l.info(v); }
void b() { String v = "a"; Runnable r = () -> l.info(v); }
void c() { final String v = "a"; new Object() { void m() { l.info(v); } }; }
void d() { final String v = "a"; class L { void m() { l.info(v); } } new L().m(); }
void e() { final String v = "a"; final int n = 3; Runnable r = () -> l.info(v + n); }
void f() { final String v = "a" + K; Runnable r = () -> l.info(v); }
void g() { final String v; v = "a"; Runnable r = () -> l.info(v); }
void h() { final String v = str(); Runnable r = () -> l.info(v); }
void i() { final int v = 3; Runnable r = () -> l.info("{}", v); }
void j(int v) { Runnable r = () -> l.info("{}", v); }
void k() { final Object v = "a"; Runnable r = () -> l.info("{}", v); }
void m() { final var v = "a"; Runnable r = () -> l.info("{}", v); }
void n() { l.info(File.separator); }
void o() { l.info("{}", File.separatorChar); }
void p() { l.info(File.pathSeparator); }
void q() { l.info("{}", File.pathSeparatorChar); }
void r() { l.info("{}", Locale.ENGLISH); }
void s() { l.info("{}", java.nio.charset.StandardCharsets.UTF_8); }
void t() { l.info("{}", Collections.EMPTY_LIST); }
void u() { l.info("{}", Thread.State.NEW); }
void v() { l.info("{}", Boolean.TRUE); }
void w() { final Integer v = 3; Runnable r = () -> l.info("{}", v); }
void x() { l.info(System.lineSeparator()); }
void y(Integer v) { Runnable r = () -> l.info("{}", v); }
}
