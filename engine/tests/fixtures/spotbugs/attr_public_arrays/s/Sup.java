package s;
public class Sup {
    @edu.umd.cs.findbugs.annotations.SuppressFBWarnings("PA_PUBLIC_ARRAY_ATTRIBUTE")
    public String[] fieldSuppressed = new String[1];
    void w() { fieldSuppressed[0] = "x"; }
}
