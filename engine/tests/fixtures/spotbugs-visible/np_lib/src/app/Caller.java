package app;
public class Caller {
  public int direct(lib.Repo r) { return r.find().length(); }
  public int stored(lib.Repo r) { String s = r.find(); return s.length(); }
  public int local(Local l) { String s = l.find(); return s.length(); }
}
