package lib;
public abstract class AbsEquals { protected int k; @Override public boolean equals(Object o) { return o instanceof AbsEquals && ((AbsEquals) o).k == k; } }
