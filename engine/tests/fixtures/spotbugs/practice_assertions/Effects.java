import java.util.*;
import java.util.concurrent.atomic.AtomicInteger;

public class Effects {
    int n; static int sn; int[] arr = new int[3]; List<String> list = new ArrayList<>(); Set<String> set = new HashSet<>(); AtomicInteger at = new AtomicInteger(); Iterator<String> it;
    boolean pure() { return n > 0; }
    boolean writes() { n = 1; return true; }
    boolean writesStatic() { sn = 1; return true; }
    static boolean staticWrites() { sn = 1; return true; }
    boolean writesArray() { arr[0] = 1; return true; }
    boolean writesLocalArray() { int[] a = new int[2]; a[0] = 1; return true; }
    boolean writesLocal() { int a = 2; a++; return a > 0; }
    boolean indirect() { return writes(); }
    boolean twoDeep() { return indirect(); }
    boolean adds() { return list.add("x"); }
    boolean writesOther(Effects e) { e.n = 2; return true; }
    boolean recursive(int k) { return k == 0 || recursive(k - 1); }
    boolean overridden() { return true; }
    boolean lazy() { if (list == null) { list = new ArrayList<>(); } return list.isEmpty(); }
    void localIncUsed() { int i = 0; assert i++ < 3; System.out.println(i); }
    void localAssign() { int i = 0; assert (i = 3) < 3; System.out.println(i); }
    void localCompound() { int i = 0; assert (i += 3) < 3; }
    void localLong() { long i = 0; assert i++ < 3; }
    void localObject() { String s; assert (s = "x" + n) != null; }
    void localBool() { boolean on = false; assert on = true; if (on) System.out.println("on"); }
    void fieldInc() { assert n++ < 3; }
    void fieldAssign() { assert (n = 3) < 3; }
    void staticAssign() { assert (sn = 3) < 3; }
    void arrayAssign() { assert (arr[0] = 3) < 3; }
    void arrayInc() { assert arr[0]++ < 3; }
    void callPure() { assert pure(); }
    void callWrites() { assert writes(); }
    void callWritesStatic() { assert writesStatic(); }
    void callStaticWrites() { assert staticWrites(); }
    void callWritesArray() { assert writesArray(); }
    void callLocalArray() { assert writesLocalArray(); }
    void callLocal() { assert writesLocal(); }
    void callIndirect() { assert indirect(); }
    void callTwoDeep() { assert twoDeep(); }
    void callAdds() { assert adds(); }
    void callOther(Effects e) { assert e.writes(); }
    void callWritesOther(Effects e) { assert writesOther(e); }
    void callRecursive() { assert recursive(2); }
    void callOverridden() { assert overridden(); }
    void callSub(Sub s) { assert s.overridden(); }
    void callFace(Face f) { assert f.go(); }
    void callAbs(Abs f) { assert f.go(); }
    void callLazy() { assert lazy(); }
    void listAdd() { assert list.add("x"); }
    void listRemove() { assert list.remove("x"); }
    void listRemoveAt() { assert list.remove(0) != null; }
    void listClear() { assert list.removeAll(list); }
    void setAdd() { assert set.add("x"); }
    void hashSetAdd(HashSet<String> h) { assert h.add("x"); }
    void arrayListAdd(ArrayList<String> h) { assert h.add("x"); }
    void mapPut(Map<String, String> m) { assert m.put("a", "b") == null; }
    void hashMapPut(HashMap<String, String> m) { assert m.put("a", "b") == null; }
    void mapGet(Map<String, String> m) { assert m.get("a") == null; }
    void contains() { assert list.contains("x"); }
    void next() { assert it.next() != null; }
    void hasNext() { assert it.hasNext(); }
    void poll(Queue<String> q) { assert q.poll() == null; }
    void offer(Queue<String> q) { assert q.offer("a"); }
    void atomic() { assert at.incrementAndGet() > 0; }
    void atomicGet() { assert at.get() > 0; }
    void builder(StringBuilder b) { assert b.append("a").length() > 0; }
    void newBuilder() { assert new StringBuilder().append("a").length() > 0; }
    void message() { assert n > 0 : n++; }
    void messageCall() { assert n > 0 : writes(); }
    void lambda() { assert list.stream().anyMatch(x -> writes()); }
    void creates() { assert new Effects().pure(); }
    void createsLocal() { assert new Box(3).v > 0; }
    void file(java.io.File f) { assert f.delete(); }
    void mkdirs(java.io.File f) { assert f.mkdirs(); }
    void exists(java.io.File f) { assert f.exists(); }
    void multi() {
        int i = 0;
        assert i
            ++ < 3;
        assert
            writes();
    }
    static boolean assertionsOn() { boolean on = false; assert on = true; return on; }
    interface Face { boolean go(); }
    static class FaceImpl implements Face { int q; public boolean go() { q = 1; return true; } }
    static abstract class Abs { abstract boolean go(); }
    static class AbsImpl extends Abs { int q; boolean go() { q = 1; return true; } }
    static class Sub extends Effects { @Override boolean overridden() { n = 3; return true; } }
    static class Box { int v; Box(int v) { this.v = v; } }
}
