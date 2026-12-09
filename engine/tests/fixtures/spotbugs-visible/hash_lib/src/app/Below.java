package app;
public class Below extends lib.Hashing { private int a; @Override public boolean equals(Object o) { return o instanceof Below && ((Below) o).a == a; } }
