import java.util.*;
public class Eff {
    int n; static int sn; int[] arr; List<String> list; Object o;
    boolean pw() { n = 1; return true; }
    boolean ret() { return n > 0; }
    boolean lw() { int a = 2; return a > 0; }
    boolean lwo() { Object a = o; return a != null; }
    boolean lwl() { long a = 3; return a > 0; }
    boolean inc() { int a = 2; a++; return true; }
    boolean par(int a) { a = 3; return a > 0; }
    boolean loop() { for (int i = 0; i < 3; i++) { if (n == i) return true; } return false; }
    boolean each() { for (String s : list) { if (s == null) return true; } return false; }
    boolean arrw() { arr[1] = 2; return true; }
    boolean arrlong(long[] x) { x[1] = 2; return true; }
    boolean arrobj(Object[] x) { x[1] = null; return true; }
    boolean newArr() { return new int[] {1, 2}.length > 1; }
    boolean varargs() { return Arrays.asList("a", "b").isEmpty(); }
    boolean calls() { return list.isEmpty(); }
    boolean callsAdd() { return list.add(""); }
    boolean callsClear() { list.clear(); return true; }
    boolean callsVoid() { v(); return true; }
    void v() { }
    boolean prints() { System.out.println(); return true; }
    boolean throwsIt() { if (n > 0) throw new IllegalStateException(); return true; }
    boolean tries() { try { return n > 0; } catch (RuntimeException e) { return false; } }
    boolean syn() { synchronized (this) { return n > 0; } }
    boolean lam() { Runnable r = () -> n = 3; return r != null; }
    boolean makes() { return new Eff() != null; }
    boolean makesList() { return new ArrayList<String>() != null; }
    boolean str() { return ("" + n).isEmpty(); }
    boolean sb() { return new StringBuilder().append("x").length() > 0; }
    static boolean sret() { return sn > 0; }
    static boolean sloc() { int a = 3; return a > 0; }
    private boolean priv() { n = 2; return true; }
    boolean over(int a) { n = 2; return true; }
    boolean over(String a) { return true; }
    void m01() { assert pw(); }
    void m02() { assert ret(); }
    void m03() { assert lw(); }
    void m04() { assert lwo(); }
    void m05() { assert lwl(); }
    void m06() { assert inc(); }
    void m07() { assert par(1); }
    void m08() { assert loop(); }
    void m09() { assert each(); }
    void m10() { assert arrw(); }
    void m11() { assert arrlong(null); }
    void m12() { assert arrobj(null); }
    void m13() { assert newArr(); }
    void m14() { assert varargs(); }
    void m15() { assert calls(); }
    void m16() { assert callsAdd(); }
    void m17() { assert callsClear(); }
    void m18() { assert callsVoid(); }
    void m19() { assert prints(); }
    void m20() { assert throwsIt(); }
    void m21() { assert tries(); }
    void m22() { assert syn(); }
    void m23() { assert lam(); }
    void m24() { assert makes(); }
    void m25() { assert makesList(); }
    void m26() { assert str(); }
    void m27() { assert sb(); }
    void m28() { assert sret(); }
    void m29() { assert sloc(); }
    void m30() { assert priv(); }
    void m31() { assert over(1); }
    void m32() { assert over(""); }
    void m33(EffB b) { assert b.w(); }
    void m34(EffB b) { assert b.r(); }
    void m35(EffB b) { assert b.pw(); }
    void m36(EffC b) { assert b.pw(); }
    void m37(ArrayDeque<String> q) { assert q.add("a"); }
    void m38(Deque<String> q) { assert q.pop() != null; }
    void m39(Queue<String> q) { assert q.add("a"); }
    void m40(Queue<String> q) { assert q.remove() != null; }
    void m41(LinkedList<String> q) { assert q.add("a"); }
    void m42(LinkedList<String> q) { assert q.removeFirst() != null; }
    void m43(Vector<String> q) { assert q.add("a"); }
    void m44(TreeSet<String> q) { assert q.add("a"); }
    void m45(TreeSet<String> q) { assert q.pollFirst() != null; }
    void m46(Map<String, String> q) { assert q.remove("a") != null; }
    void m47(Map<String, String> q) { assert q.putIfAbsent("a", "b") != null; }
    void m48(Map<String, String> q) { assert q.computeIfAbsent("a", x -> x) != null; }
    void m49(java.util.concurrent.ConcurrentHashMap<String, String> q) { assert q.put("a", "b") != null; }
    void m50(java.util.concurrent.ConcurrentMap<String, String> q) { assert q.put("a", "b") != null; }
    void m51(Collection<String> q) { assert q.add("a"); }
    void m52(Collection<String> q) { assert q.remove("a"); }
    void m53(Collection<String> q) { assert q.retainAll(q); }
    void m54(Collection<String> q) { assert q.addAll(q); }
    void m55(List<String> q) { assert q.set(0, "a") != null; }
    void m56(List<String> q) { assert q.addAll(0, q); }
    void m57(List<String> q) { assert q.removeIf(x -> true); }
    void m58(StringBuffer q) { assert q.reverse() != null; }
    void m59(StringBuilder q) { assert q.reverse() != null; }
    void m60(StringBuilder q) { assert q.insert(0, "a") != null; }
    void m61(StringBuffer q) { assert q.append("a") != null; }
    void m62(BitSet q) { assert q.get(1); }
    void m63(Collections c) { assert Collections.addAll(list, "a"); }
    void m64() { assert Collections.replaceAll(list, "a", "b"); }
    void m65(java.util.regex.Matcher m) { assert m.find(); }
    void m66(java.io.InputStream m) throws Exception { assert m.read() > 0; }
    void m67(java.util.concurrent.locks.Lock m) { assert m.tryLock(); }
    void m68(Properties p) { assert p.setProperty("a", "b") == null; }
    void m69(Hashtable<String, String> p) { assert p.put("a", "b") == null; }
    void m70(TreeMap<String, String> p) { assert p.put("a", "b") == null; }
    void m71(TreeMap<String, String> p) { assert p.pollFirstEntry() == null; }
    void m72(LinkedHashSet<String> p) { assert p.add("a"); }
    void m74(Random p) { assert p.nextInt() > 0; }
    void m75(Set<String> p) { assert p.remove("a"); }
    void m76(Set<String> p) { assert p.addAll(p); }
    void m77(EnumSet<Thread.State> p) { assert p.add(Thread.State.NEW); }
    void m78(Object[] x) { assert System.identityHashCode(x) > 0; }
    void m79(Eff e) { assert e != null && e.pw() && list.add("x"); }
    void m80() { int i = 0; if (i++ > 2) return; assert ret(); i++; }
    void m81() { int i = 0; assert ret() : i++; }
    void m82() { int i = 0; assert ret() : "" + pw(); }
    void m83() { boolean ok; assert (ok = ret()) || true; n = 3; }
    void m85() { assert ret(); n = 4; pw(); }
    void m86() { assert n > 0 ? pw() : ret(); }
    void m87() { long i = 0; double d = 0; assert (i = 3) > 0; assert (d = 3) > 0; }
    void m88(Object x) { assert x instanceof String s && s.isEmpty(); }
    void m89() { assert new Box(1).w(); }
    static class EffB { int k; boolean w() { k = 1; return true; } boolean r() { return k > 0; } boolean pw() { return true; } }
    static class EffC extends Eff { }
    static class Box { int v; Box(int v) { this.v = v; } boolean w() { v = 1; return true; } }
}
