package lib;
public class Base { private int a; @Override public boolean equals(Object o) { return o instanceof Base && ((Base) o).a == a; } @Override public int hashCode() { return a; } }
