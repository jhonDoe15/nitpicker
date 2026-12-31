package streams; import java.io.*; import java.util.*;
class Os { File f; Class<?> cl; StringBuilder sb; List<Object> lst; java.security.KeyStore ks; Object o; Hashtable<Object,Object> ht; java.security.Provider pv; void ln(Object o) { }
 void m0() throws Exception { ks.load(new FileInputStream(f), null); }
 void m1() throws Exception { ks.store(new FileOutputStream(f), null); }
 void m2() throws Exception { pv.load(new FileInputStream(f)); }
 void m3() throws Exception { ht.equals(new FileInputStream(f)); }
 void m4() throws Exception { this.equals(new FileInputStream(f)); }
 void m5() throws Exception { new Mp().equals(new FileInputStream(f)); }
 void m6() throws Exception { new Mp().load(new FileInputStream(f)); }
 void m7() throws Exception { new Mp().store(new FileOutputStream(f), null); }
 void m8() throws Exception { new Mp().go(new FileInputStream(f)); }
 void m9() throws Exception { new Mq().load(new FileInputStream(f)); }
 void m10() throws Exception { new Mq().store(new FileInputStream(f)); }
 void m11() throws Exception { ln(new FileInputStream(f)); }
 void m12() throws Exception { o.equals(new FileInputStream(f)); }
 void m13() throws Exception { Objects.equals(o, new FileInputStream(f)); }
 void m14() throws Exception { ht.put(new FileInputStream(f), 1); }
 void m15() throws Exception { ks.setKeyEntry(null, null, null); }
 void m16() throws Exception { new Mx().store(new FileInputStream(f)); }
 void m17() throws Exception { new Mz().save(new FileInputStream(f), null); }
 void m18() throws Exception { lst.contains(new FileInputStream(f)); }
 void m19() throws Exception { cl.cast(new FileInputStream(f)); }
 void m20() throws Exception { String.valueOf(new FileInputStream(f)); }
 void m21() throws Exception { sb.append(new FileInputStream(f)); }
}
class Mp extends Properties { void go(InputStream i) throws IOException { load(i); super.load(new FileInputStream("a")); load(new FileInputStream("a")); } }
class Mq { void load(InputStream i) { } void store(InputStream i) { } }
 class Mx { static void store(InputStream i) { } }
 class Mz { void save(InputStream i, Object q) { } }