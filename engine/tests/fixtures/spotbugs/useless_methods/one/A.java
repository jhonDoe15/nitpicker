package one;
import java.util.*;
class A {
  void c1() { try { final List<long[]> m = new LinkedList<>(); while (true) { m.add(new long[1024]); } } catch (OutOfMemoryError ex) { } }
  void c2() { final List<long[]> m = new LinkedList<>(); while (true) { m.add(new long[1024]); } }
  void c3() { final List<long[]> m = new LinkedList<>(); m.add(new long[1024]); m.add(new long[1024]); }
  void c4() { try { final List<long[]> m = new LinkedList<>(); m.add(new long[1024]); m.add(new long[1024]); } catch (OutOfMemoryError ex) { } }
  void c5() { try { final List<long[]> m = new ArrayList<>(); while (true) { m.add(new long[1024]); } } catch (OutOfMemoryError ex) { } }
  void c6() { try { final List<Object> m = new ArrayList<>(); while (true) { m.add(new Object()); } } catch (OutOfMemoryError ex) { } }
  void c7() { final List<Object> m = new ArrayList<>(); for (int i = 0; i < 9; i++) { m.add("a"); } }
  void c8() { final List<Object> m = new ArrayList<>(); for (int i = 0; i < 9; i++) { m.add(new Object()); } }
  void c9() { final List<Object> m = new LinkedList<>(); for (int i = 0; i < 9; i++) { m.add(new int[4]); } }
  void d1() { try { final List<long[]> m = new LinkedList<>(); while (true) { m.add(new long[1024]); } } catch (RuntimeException ex) { } }
  void d2() { try { final List<long[]> m = new LinkedList<>(); while (true) { m.add(new long[1024]); } } catch (OutOfMemoryError ex) { m2(); } }
  void d3() { try { final List<long[]> m = new LinkedList<>(); while (true) { m.add(new long[1024]); m.clear(); } } catch (OutOfMemoryError ex) { } }
  void d4() { long[] a = new long[1024]; a[0] = 1; a[1] = 2; a[2] = 3; }
  void d5() { try { long[] a = new long[1024]; a[0] = 1; a[1] = 2; } catch (OutOfMemoryError e) { } }
  void d6() { final List<long[]> m = new LinkedList<>(); m.add(new long[1024]); }
  void d7() { final Map<String, String> m = new HashMap<>(); m.put("a", "b"); m.put("c", "d"); }
  void d8() { final StringBuilder m = new StringBuilder(); m.append("a"); m.append("b"); }
  private void m2() { }
}
