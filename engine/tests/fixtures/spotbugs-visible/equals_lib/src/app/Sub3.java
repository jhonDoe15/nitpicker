package app;
public class Sub3 extends lib.Base { @Override public boolean equals(Object o) { if (o instanceof lib.Other) { return true; } return false; } @Override public int hashCode() { return 2; } }
