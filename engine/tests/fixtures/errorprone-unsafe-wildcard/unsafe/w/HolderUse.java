package w;
class HolderUse { void m(Holder<Integer> h, Holder<?> any) { h.set(null); any.set(null); Object x = h.get(); } }
