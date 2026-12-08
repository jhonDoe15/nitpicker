package w;
class Probes2 { static <T extends Number> Box<T> mk(T t) { return new Box<>(t); } Object m(java.util.List<? super Integer> l) { var x = l; Object y = java.util.List.of(x); Object z = mk(null); Box<? extends Number> w = c() ? mk(1) : mk(2.0); return java.util.Map.of(l, w); } boolean c() { return true; } }
