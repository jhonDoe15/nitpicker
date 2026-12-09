package app;
public class Own { private int a; @Override public boolean equals(Object o) { return o instanceof Own && ((Own) o).a == a; } }
