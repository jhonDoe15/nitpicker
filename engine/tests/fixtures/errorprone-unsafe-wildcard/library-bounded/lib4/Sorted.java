package lib4;
public interface Sorted<S extends Comparable<S>> { Cmp<? super S> order(); default Cmp<? super S> fallback() { return null; } }
