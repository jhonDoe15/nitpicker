package app;
public class OverPlain extends lib.Plain { @Override public boolean equals(Object o) { return o instanceof OverPlain && ((OverPlain) o).k == k; } }
