package app; public class Sub4 extends lib.Base { @Override public boolean equals(Object o) { if (o instanceof Plain) { return true; } return false; } @Override public int hashCode() { return 4; } }
