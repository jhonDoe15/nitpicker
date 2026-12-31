package entries; import java.util.*; import java.util.Map.Entry; import java.util.concurrent.*;
class Ee { Map<String,String> fm; Set<Entry<String,String>> fs; List<Entry<String,String>> fl; boolean b;
 void a1(HashMap<String,String> m, Set<Object> s) { s.addAll(m.entrySet()); }
 void a2(IdentityHashMap<String,String> m, Set<Object> s) { s.addAll(m.entrySet()); }
 void a3(EnumMap<Thread.State,String> m, Set<Object> s) { s.addAll(m.entrySet()); }
 void a4(SortedMap<String,String> m, Set<Object> s) { s.addAll(m.entrySet()); }
 void a5(NavigableMap<String,String> m, Set<Object> s) { s.addAll(m.entrySet()); }
 void a6(ConcurrentHashMap<String,String> m, Set<Object> s) { s.addAll(m.entrySet()); }
 void a7(WeakHashMap<String,String> m, Set<Object> s) { s.addAll(m.entrySet()); }
 void a8(Hashtable<String,String> m, Set<Object> s) { s.addAll(m.entrySet()); }
 void a9(AbstractMap<String,String> m, Set<Object> s) { s.addAll(m.entrySet()); }
 void b1(MyM m, Set<Object> s) { s.addAll(m.entrySet()); }
 void b2(MyI m, Set<Object> s) { s.addAll(m.entrySet()); }
 void b3(Map<String,String> m, Set<Object> s) { Set<Entry<String,String>> q = m.entrySet(); s.addAll(q); }
 void b4(Map<String,String> m, Set<Object> s) { Set<Entry<String,String>> q; if (b) q = m.entrySet(); else q = fs; s.addAll(q); }
 void b5(Map<String,String> m, Set<Object> s) { Collection<Entry<String,String>> q = (Collection<Entry<String,String>>) (Object) m.entrySet(); s.addAll(q); }
 void b6(Map<String,String> m, Set<Object> s) { fs = m.entrySet(); s.addAll(fs); }
 void b7(Map<String,String> m, Own s) { s.addAll(m.entrySet()); }
 void b8(Map<String,String> m, Own s) { s.addAll2(m.entrySet()); Own.addAll3(m.entrySet()); }
 void b9(Map<String,String> m) { Own.addAll(m.entrySet(), 1); Own.addAllS(m.entrySet()); }
 void c1(Map<String,String> m, Deque<Object> s) { s.addAll(m.entrySet()); }
 void c2(Map<String,String> m, CopyOnWriteArrayList<Object> s) { s.addAll(m.entrySet()); }
 Object c3(Map<String,String> m) { return new CopyOnWriteArraySet<>(m.entrySet()); }
 Object c4(Map<String,String> m) { return new CopyOnWriteArrayList<>(m.entrySet()); }
 Object c5(Map<String,String> m) { return new ConcurrentSkipListSet<>(m.entrySet()); }
 Object c6(Map<String,String> m) { return new MyS(m.entrySet()); }
 Object c7(Map<String,String> m) { return new Own(m.entrySet()); }
 Object c8(Map<String,String> m) { return Set.copyOf(m.entrySet()); }
 Object c9(Map<String,String> m) { Object o = new HashSet<>(m.entrySet()); o = new HashSet<>(m.entrySet()); return o; }
 Object d1(Map<String,String> m) { return new HashSet<>(b ? m.entrySet() : null); }
 Object d2(Map<String,String> m) { return new HashSet<>(b ? null : m.entrySet()); }
 Object d3(Map<String,String> m) { return new HashSet<>(Collections.unmodifiableSet(m.entrySet())); }
 Object d4(Map<String,String> m) { Set<Entry<String,String>> q = m.entrySet(), z = q; return new HashSet<>(z); }
 Object d5(Map<String,String> m) { Set<Entry<String,String>> q; return new HashSet<>(q = m.entrySet()); }
 Runnable d6(Map<String,String> m) { return () -> fs.addAll(m.entrySet()); }
 Runnable d7(Map<String,String> m) { Set<Entry<String,String>> q = m.entrySet(); return () -> fs.addAll(q); }
 void d8(Object m, Set<Object> s) { s.addAll(((Map<String,String>) m).entrySet()); }
 void d9(MyM m, Set<Object> s) { s.addAll(m.entrySet(1)); }
 <T extends Map<String,String>> void e1(T m, Set<Object> s) { s.addAll(m.entrySet()); }
 void e2(Map<String,String> m, Collection<Object> s) {
  s.addAll(
    m.entrySet());
 }
 Object e3(Map<String,String> m) {
  return new HashSet<>(
    m
     .entrySet());
 }
 void e4(Map<String,String> m, Set<Object> s) { for (int i = 0; i < 3; i++) { s.addAll(m.entrySet()); } s.addAll(m.entrySet()); }
 void e5(Map<String,String> m, Set<Object> s) { Set<Entry<String,String>> q = m.entrySet(); q = m.entrySet(); s.addAll(q); }
 void e6(Map<String,String> m, Set<Object> s) { Set<Entry<String,String>> q = m.entrySet(); if (q.isEmpty()) return; s.addAll(q); }
 static Set<Entry<String,String>> entrySet() { return null; }
 void e7(Set<Object> s) { s.addAll(entrySet()); }
 class In extends HashMap<String,String> { void z(Set<Object> s) { s.addAll(entrySet()); } void z2(Set<Object> s) { s.addAll(this.entrySet()); } void z3(Set<Object> s) { s.addAll(super.entrySet()); } }
 class Ls extends ArrayList<Object> { void z(Map<String,String> m) { addAll(m.entrySet()); } }
}
class MyM extends HashMap<String,String> { Set<Object> entrySet(int i) { return null; } }
interface MyI extends Map<String,String> { }
class MyS extends HashSet<Object> { MyS(Collection<?> c) { super(c); } }
class Own { Own() { } Own(Set<?> s) { } boolean addAll(Collection<?> c) { return true; } boolean addAll2(Collection<?> c) { return true; } static boolean addAll3(Collection<?> c) { return true; } static boolean addAll(Collection<?> c, int i) { return true; } static boolean addAllS(Collection<?> c) { return true; } }
