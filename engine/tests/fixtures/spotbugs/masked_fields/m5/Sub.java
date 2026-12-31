package m5; class Sub extends Base {
 protected Object f0 = (Object) v();
 protected int[] f1 = (int[]) v();
 protected java.util.List f2 = (java.util.List) v();
 protected java.util.Collection f3 = (java.util.Collection) v();
 protected java.util.Set f4 = (java.util.Set) v();
 protected java.util.Map f5 = (java.util.Map) v();
 protected java.util.Queue f6 = (java.util.Queue) v();
 protected Iterable f7 = (Iterable) v();
 protected java.util.Iterator f8 = (java.util.Iterator) v();
 protected java.util.ArrayList f9 = (java.util.ArrayList) v();
 protected java.util.HashMap f10 = (java.util.HashMap) v();
 protected java.util.Hashtable f11 = (java.util.Hashtable) v();
 protected java.util.Properties f12 = (java.util.Properties) v();
 protected java.util.Vector f13 = (java.util.Vector) v();
 protected java.util.Date f14 = (java.util.Date) v();
 protected StringBuilder f15 = (StringBuilder) v();
 protected StringBuffer f16 = (StringBuffer) v();
 protected java.util.SortedMap f17 = (java.util.SortedMap) v();
 protected java.util.concurrent.ConcurrentMap f18 = (java.util.concurrent.ConcurrentMap) v();
 protected java.util.concurrent.ConcurrentHashMap f19 = (java.util.concurrent.ConcurrentHashMap) v();
 protected java.util.TreeSet f20 = (java.util.TreeSet) v();
 protected java.util.BitSet f21 = (java.util.BitSet) v();
 protected My f22 = (My) v();
 protected Object[] f23 = (Object[]) v();
 protected java.util.LinkedList f24 = (java.util.LinkedList) v();
 protected java.util.Deque f25 = (java.util.Deque) v();
 protected java.util.Dictionary f26 = (java.util.Dictionary) v();
 protected java.util.Random f27 = (java.util.Random) v();
 protected java.io.InputStream f28 = (java.io.InputStream) v();
 protected Base f29 = (Base) v();
 protected java.util.concurrent.atomic.AtomicInteger f30 = (java.util.concurrent.atomic.AtomicInteger) v();
 protected java.util.stream.Stream f31 = (java.util.stream.Stream) v();
 protected Integer f32 = (Integer) v();
 protected Runnable f33 = (Runnable) v();
 protected java.util.concurrent.BlockingQueue f34 = (java.util.concurrent.BlockingQueue) v();
 protected java.util.AbstractList f35 = (java.util.AbstractList) v();
 protected byte[] f36 = (byte[]) v();
 protected java.util.Enumeration f37 = (java.util.Enumeration) v();
 protected java.util.WeakHashMap f38 = (java.util.WeakHashMap) v();
 protected java.util.EnumMap f39 = (java.util.EnumMap) v();
 protected int initw; void init() { initw = 1; }
 protected int initw2; void initialize() { initw2 = 1; }
 protected int initblock; { initblock = 1; }
 protected int lambda; Runnable r1 = () -> { lambda = 1; };
 protected int incr; void x1() { incr++; }
 protected int selfonly; void x2() { selfonly = selfonly; }
 protected int privm; Sub(int a) { x3(); } Sub() { } private void x3() { privm = 1; }
 protected int nested; class In { void x4() { nested = 1; } }
 protected int ctornested; class In4 { In4() { ctornested = 1; } }
 protected int anon; Object an() { return new Object() { { anon = 1; } }; }
 protected int innerread; class In5 { int x4() { return innerread; } }
 protected int twom; int x6() { return twom; } int x7() { return twom; }
}
