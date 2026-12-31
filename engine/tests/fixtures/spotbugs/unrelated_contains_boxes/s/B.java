package s;
import java.util.*;
class B {
  short sh(){ return 1; } int in(){ return 1; } char ch(){ return 'a'; } long lo(){ return 1; }
  boolean a1(Map<Integer,String> m){ Integer i = (int) sh(); return m.containsKey(i); }
  boolean a2(Map<Integer,String> m){ return m.containsKey((int) sh()); }
  boolean a3(Map<Integer,String> m){ return m.containsKey(sh()); }
  boolean a4(Map<Short,String> m){ Short i = 5; return m.containsKey(i); }
  boolean a5(Map<Short,String> m){ return m.containsKey(5); }
  boolean a6(Map<Short,String> m){ Short i = (short) in(); return m.containsKey(i); }
  boolean a7(Map<Long,String> m){ long i = in(); return m.containsKey(i); }
  boolean a8(Map<Long,String> m){ Long i = (long) in(); return m.containsKey(i); }
  boolean a9(Map<Integer,String> m){ int i = ch(); return m.containsKey(i); }
  boolean a10(Map<Character,String> m){ int i = ch(); return m.containsKey(i); }
  boolean a11(Map<Character,String> m){ return m.containsKey((char) in()); }
  boolean a12(Map<Character,String> m){ Character c = 65; return m.containsKey(c); }
  boolean a13(Map<Long,String> m){ Object c = in(); return m.containsKey(c); }
  boolean a14(Map<Long,String> m){ Object c = (long) in(); return m.containsKey(c); }
  boolean a15(Integer m){ Object c = (long) in(); return m.equals(c); }
  boolean a16(Integer m){ Object c = (int) sh(); return m.equals(c); }
  boolean a17(Long m){ return m.equals(in()); }
  boolean a18(Long m){ return m.equals((long) in()); }
  boolean a19(Long m){ return m.equals(lo() + 1); }
  boolean a20(Long m){ return m.equals(0); }
  boolean a21(Long m){ Integer z = (int) sh(); return z == m.intValue() || z.equals(m); }
  boolean a22(Integer m){ Integer z = (int) sh(); return z == m; }
  boolean a23(Integer m){ Object z = (int) sh(); return z == m; }
  boolean a24(Short m){ Short z = 5; return z == m; }
  boolean a25(Double m){ Double z = (double) in(); return m.equals(z) || m.equals((float) in()); }
  boolean a26(Set<Long> m, int k){ long z = k; z += 1; Long w = z; return m.contains(w); }
  boolean a27(Set<Long> m, int k){ long z; z = k; return m.contains(z); }
  boolean a28(Set<Integer> m, byte k){ return m.contains(+k); }
  boolean a29(Set<Integer> m, byte k, boolean b){ return m.contains(b ? k : 5000); }
  boolean a30(Set<Integer> m, byte k, boolean b, int n){ return m.contains(b ? k : n); }
  long f; Long g = 5L;
  boolean a31(Set<Long> m, int k){ return m.contains(f = k); }
}
