package c;

import java.security.MessageDigest;
import java.security.Signature;
import javax.crypto.Cipher;

public class F {
  static final String NC2 = "D" + "ES".length();

  void a() throws Exception { Cipher.getInstance("AES/CBC/PKCS5Padding".trim()); }
  void b() throws Exception { MessageDigest.getInstance("MD5".trim()); }
  void c() throws Exception { Cipher.getInstance(new StringBuilder("AES/CBC/PKCS5Padding").toString()); }
  void d() throws Exception { Cipher.getInstance(new StringBuffer("AES/CBC/PKCS5Padding").toString()); }
  void e() throws Exception { Cipher.getInstance("DES".length() + ""); }
  void f() throws Exception { Cipher.getInstance("DE" + "DES".length()); }
  void g() throws Exception { String z = "AES/"; z += "CBC/PKCS5Padding"; Cipher.getInstance(z); }
  void h() throws Exception { Cipher.getInstance(NC2); }
  void i() throws Exception { Cipher.getInstance("AES/CBC/PKCS5Padding".strip()); }
  void j() throws Exception { Cipher.getInstance(new StringBuilder("AES/").append("CBC/PKCS5Padding").toString()); }
  void k() throws Exception { Signature.getInstance("MD5withRSA".trim()); }
  void l(boolean p) throws Exception { String z = "AES"; if (p) { z = "DES"; } else { z = "DES"; } Cipher.getInstance(z); }
  void m() throws Exception { String z; try { z = "DES"; } finally { z = "DES"; } Cipher.getInstance(z); }
  void n() throws Exception { String z = "AES"; try { z = "DES"; } catch (RuntimeException ex) { } Cipher.getInstance(z); }
  void o(boolean p) throws Exception { String z; do { z = "DES"; } while (p); Cipher.getInstance(z); }
  void q(int p) throws Exception { String z = switch (p) { case 1 -> "DES"; default -> "DES"; }; Cipher.getInstance(z); }
  void r() { final String fz = "DES"; Runnable run = () -> { try { Cipher.getInstance(fz); } catch (Exception ex) { } }; }
  void s() throws Exception { final boolean B = true; Cipher.getInstance(B ? "DES" : "AES"); }
  void t() throws Exception { Cipher.getInstance("DES" == "DES" ? "DES" : "AES"); }
  void u(boolean p) throws Exception { String z = "AES"; if (p) { z = "DES"; } else { z = "AES"; } Cipher.getInstance(z); }
  void v() throws Exception { String z = "DES"; try { z = "AES"; } catch (RuntimeException ex) { z = "DES"; } Cipher.getInstance(z); }
}
