package app;
public class PlainCmp implements Comparable<PlainCmp> { private int k; public int compareTo(PlainCmp o) { return Integer.compare(k, o.k); } }
