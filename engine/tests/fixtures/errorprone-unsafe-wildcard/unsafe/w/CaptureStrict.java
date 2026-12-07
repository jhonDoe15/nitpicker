package w;
class CaptureStrict { void m(Holder<? super Integer> h) { h.set(null); Object x = java.util.List.of(h.get()); } }
