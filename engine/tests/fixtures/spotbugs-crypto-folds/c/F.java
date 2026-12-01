package c;

import java.security.MessageDigest;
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
}
