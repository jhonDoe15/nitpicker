package app;
public class Plain { private int k; @Override public boolean equals(Object o) { if (o instanceof String) { return true; } return false; } @Override public int hashCode() { return k; } }
