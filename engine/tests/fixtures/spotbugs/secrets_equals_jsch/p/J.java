package p;
import com.jcraft.jsch.*;
public class J {
    static final byte[] PB = {1, 2};
    static final String PS = "ps";
    void a(JSch j) { j.addIdentity("k", "phrase".getBytes()); }
    void b(JSch j) { j.addIdentity("k", "pub", "phrase".getBytes()); }
    void c(JSch j) { j.addIdentity("n", "prv".getBytes(), "pub".getBytes(), "phrase".getBytes()); }
    void d(JSch j, byte[] x) { j.addIdentity("n", x, x, "phrase".getBytes()); }
    void e(JSch j, byte[] x) { j.addIdentity("n", "prv".getBytes(), x, x); }
    void f(JSch j) { j.addIdentity("k", new byte[] {1, 2}); }
    void g(JSch j) { j.addIdentity("k", PB); }
    void h(JSch j) { j.addIdentity("k", PS.getBytes()); }
    void i(JSch j) { j.addIdentity("k", "phrase".getBytes(java.nio.charset.StandardCharsets.UTF_8)); }
    void k(JSch j, String v) { j.addIdentity("k", v.getBytes()); }
    void l(JSch j) { byte[] p = "phrase".getBytes(); j.addIdentity("k", p); }
    void m(JSch j) { j.addIdentity("k", "pub", "phrase".getBytes()); j.addIdentity("k2", "phrase2".getBytes()); }
    void n(Session s) { s.setPassword("bytes".getBytes()); }
    void o(Session s) { s.setPassword(new byte[] {1}); }
    void q(JSch j) { j.addIdentity("k", "phrase"); }
    void r(JSch j) { j.addIdentity("k", PS); }
    void s(JSch j) { j.addIdentity("k", "phrase".toCharArray().toString().getBytes()); }
    void t(JSch j) { j.addIdentity("k", "".getBytes()); }
}
