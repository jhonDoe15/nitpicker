package c;
import javax.crypto.Cipher;
public class D {
  static String st = "DES";
  static String blk;
  static { blk = "DES"; }
  static final String NC = new String("DES");
  String inst = "DES";
  String ctor;
  D() { ctor = "DES"; }
  static String id(String s) { return s; }
  void a() throws Exception { Cipher.getInstance(new String("DES")); }
  void b() throws Exception { Cipher.getInstance(String.valueOf("DES")); }
  void c() throws Exception { Cipher.getInstance("des".toUpperCase()); }
  void d() throws Exception { Cipher.getInstance("DES".toLowerCase()); }
  void e() throws Exception { Cipher.getInstance("DES".substring(0)); }
  void f() throws Exception { Cipher.getInstance(id("DES")); }
  void g() throws Exception { String t = "des".toUpperCase(); Cipher.getInstance(t); }
  void h() throws Exception { Cipher.getInstance(NC); }
  void i() throws Exception { Cipher.getInstance(st); }
  void j() throws Exception { Cipher.getInstance(blk); }
  void k() throws Exception { Cipher.getInstance(O.blk); }
  void l() throws Exception { Cipher.getInstance(inst); }
  void m() throws Exception { Cipher.getInstance(ctor); }
  void n() throws Exception { Cipher.getInstance(N.g); }
  void o() throws Exception { String w = "DE"; w += "S"; Cipher.getInstance(w); }
  void p(String p) throws Exception { Cipher.getInstance("DES" + p); }
  void q() throws Exception { javax.crypto.KeyGenerator.getInstance(id("DES")); }
  static class N { static String g = "DES"; }
}
class O { static String blk; static { blk = "DES"; } }
