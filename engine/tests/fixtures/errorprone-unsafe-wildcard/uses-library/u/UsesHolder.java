package u;
class UsesHolder { void m(lib.Holder<Integer> h, lib.Holder<?> any) { h.set(null); any.set(null); Object x = java.util.List.of(h.get()); } }
