package w;
class Uses { <U> void take(Box<? super U> b) {} void m(Holder<Integer> h) { take(null); h.set(null); Object x = java.util.List.of(h.get()); } }
