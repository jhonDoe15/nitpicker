package a.loops;

import java.util.*;

class Loops {
    List<Object> list = new ArrayList<>();
    Object[] arr;
    Object field;
    int[] ints;
    void a() {
        for (int i = 0; i < 3; i++) { Object o = new Object(); }
        for (Object o = new Object(); o != null; o = new Object()) { }
        for (Object o : new Object[] { new Object() }) { use(o); }
        for (Object p : list) { for (Object o : new Object[] { new Object() }) { use(o); } }
        for (Object p : list) for (Object o = new Object(); ;) { use(o); }
        while (new Object() != null) { throw new RuntimeException(); }
        do { arr[0] = new Object(); field = new Object(); int[] x = { 1 }; int[] y = new int[] { 1 }; } while (new Object() == null);
        while (true) { field = new Object(); break; }
        while (true) { use(new Object()); use(1); break; }
        while (true) { if (field == null) field = new Object(); break; }
        while (true) { if (field == null) { field = new Object(); } break; }
        while (true) { list.add(new Object()); this.list.add(wrap(new Object())); use(list.add(new Object())); }
    }
    Object b() {
        while (true) { list.add(null); return new Object(); }
    }
    Object c() {
        for (;;) { return wrap(new Object()); }
    }
    void d() {
        for (;;) { throw wrapped(new RuntimeException(new Object().toString())); }
    }
    void e() {
        list.forEach(x -> { Object o = new Object(); });
        for (Object o : list) { Runnable r = () -> new Object(); Object q = new Object() { Object z = new Object(); }; }
        for (Object o : list) { arr[new Object().hashCode()] = 1; arr[1] = use(new Object()); arr = new Object[3]; (new int[3][])[0] = null; }
        for (Object o : list) { class L { Object f = new Object(); void m() { new Object(); } } }
        for (Object o : list) { Map<String, Object> m = null; m.put("", new Object()); Collections.addAll(list, new Object()); unknown.add(new Object()); new ArrayList<Object>().add(new Object()); }
        for (Object o : list) switch (1) { case 1: field = new Object(); break; default: use(new Object()); }
        for (Object o : list) { switch (1) { case 1 -> { field = new Object(); break; } default -> use(new Object()); } }
        for (int i = new int[] { 1 }.length; i < new int[] { 1 }.length; i += new int[] { 2 }.length) { }
        for (Object o : list) { arr[0] = arr[1] = new Object(); arr[0] = field = new Object(); field = arr[1] = new Object(); }
        for (Object o : list) { add(new Object()); super.toString().concat(new String()); }
        for (Object o : list) { int[][] q = new int[2][]; int[] w; w = new int[] { 1 }; ints = new int[1]; }
    }
    void add(Object o) { }
    Object use(Object o) { return o; }
    Object wrap(Object o) { return o; }
    RuntimeException wrapped(Exception o) { return null; }
    class Mine extends ArrayList<Object> {
        void f() { while (true) { add(new Object()); this.add(new Object()); super.add(new Object()); } }
    }
    { while (true) { new Object(); } }
    enum E { A; { for (;;) new Object(); } }
}
