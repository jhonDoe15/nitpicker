package app;
public class Sub2 extends lib.Base2 implements Comparable<Sub2> { private int k; public int compareTo(Sub2 o) { return Integer.compare(k, o.k); } }
