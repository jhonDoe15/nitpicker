package app;
public class Eq extends lib.Base { private int x; @Override public boolean equals(Object o) { Eq e = (Eq) o; return e.x == x; } @Override public int hashCode() { return x; } }
