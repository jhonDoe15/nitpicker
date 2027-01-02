package boxes; import java.util.*; import java.util.function.*; import java.util.concurrent.*;
class Bx { Object o; Number n; Integer il; Comparable<Character> c; List<Object> lst; List<Integer> ls; ScheduledExecutorService ex; <T> void t(T a) { } <T> void own(Supplier<T> s) { } void own2(IntSupplier s) { }
 void m0() throws Exception { Object z = (boolean) o; }
 void m1() throws Exception { Boolean z = (boolean) o; }
 void m2() throws Exception { Object z = (int) o; }
 void m3() throws Exception { Integer z = (int) n; }
 void m4() throws Exception { Object z = (Object) (boolean) o; }
 void m5() throws Exception { lst.add((int) o); }
 void m6() throws Exception { lst.add((Integer) o); }
 void m7() throws Exception { lst.add((int) (Integer) o); }
 void m8() throws Exception { ex.schedule(() -> (boolean) o, 0, null); }
 void m9() throws Exception { ex.schedule(() -> { return (boolean) o; }, 0, null); }
 void m10() throws Exception { ex.submit(() -> { if (o == null) return false; return (int) il > 0; }); }
 void m11() throws Exception { ex.submit(() -> il.intValue()); }
 void m12() throws Exception { ex.submit(() -> { return il.intValue(); }); }
 void m13() throws Exception { ex.submit(() -> { il.intValue(); }); }
 void m14() throws Exception { ex.execute(() -> il.intValue()); }
 void m15() throws Exception { Supplier<Integer> z = () -> (int) o; }
 void m16() throws Exception { IntSupplier z = () -> (int) o; }
 void m17() throws Exception { ls.stream().map(x -> (int) x); }
 void m18() throws Exception { ls.stream().map(x -> x.intValue()).toList(); }
 void m19() throws Exception { ls.stream().mapToInt(x -> x.intValue()).sum(); }
 void m20() throws Exception { Optional.of(o).map(x -> (long) x).get(); }
 void m21() throws Exception { Object z = (long) (int) o; }
 void m22() throws Exception { Comparable<?> z = (int) o; }
 void m23() throws Exception { t((int) o); }
 void m24() throws Exception { Object z = (char) c; }
 void m25() throws Exception { own(() -> (int) o); }
 void m26() throws Exception { own2(() -> (int) o); }
 void m27() throws Exception { new Th<>(() -> (int) o); }
 void m28() throws Exception { ls.stream().filter(x -> (boolean) o); }
 void m29() throws Exception { CompletableFuture.supplyAsync(() -> (int) o); }
 void m30() throws Exception { ls.stream().reduce(0, (a, b) -> (int) o); }
}
class Th<T> { Th(Callable<T> c) { } }
