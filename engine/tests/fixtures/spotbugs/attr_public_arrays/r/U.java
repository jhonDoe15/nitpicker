package r;
public abstract class U {
    public String[] abs = new String[1];
    public Object[] fromParam;
    void a(String v) { abs[0] = v; }
    void b(Object[] o) { fromParam = o; fromParam[0] = "q"; }
}
