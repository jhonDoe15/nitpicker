package r;
public final class T {
    public String[] first = new String[1];
    public String[] second = new String[1];
    void a() { second[0] = "b"; first[0] = "a"; }
    String b() { return first[0] + second[0]; }
}
