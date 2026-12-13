package r;
import java.util.*;
import java.util.function.*;
public class S {
    public static String[] staticStrings = new String[2];
    public static final String[] staticFinalStrings = new String[2];
    public final String[] finalStrings = new String[2];
    public String[] plain = new String[2];
    public String[] ctorOnly = new String[2];
    public String[] copied = new String[2];
    public String[] lambdaWritten = new String[2];
    public String[] initWritten = new String[2];
    public String[] otherWritten = new String[2];
    public String[] innerWritten = new String[2];
    public String[] anonWritten = new String[2];
    public String[] never = new String[2];
    public String[][] matrix = new String[2][2];
    public Integer[] boxed = new Integer[2];
    public List<String>[] lists;
    public Object[] objs = new Object[1];
    public String[] readOnly = new String[1];
    public String[] incremented = new String[1];
    protected String[] prot = new String[1];
    String[] pkg = new String[1];
    private String[] priv = new String[1];
    public String[] twice = new String[2];
    public String[] viaLocal = new String[2];
    public String[] viaThis = new String[2];
    public S() { ctorOnly[0] = "c"; }
    public void init() { initWritten[0] = "i"; }
    void w1() { staticStrings[0] = "s"; staticFinalStrings[0] = "sf"; finalStrings[0] = "f"; plain[1] = "p"; }
    void w2() { System.arraycopy(new String[]{"a"}, 0, copied, 0, 1); }
    void w3() { Runnable r = () -> lambdaWritten[0] = "l"; r.run(); }
    void w4() { new Object() { void go() { anonWritten[0] = "a"; } }.go(); }
    class Inner { void go() { innerWritten[0] = "n"; } }
    void w5() { matrix[0][1] = "m"; boxed[0] = 1; objs[0] = new Object(); }
    String r1() { return readOnly[0]; }
    void w6() { prot[0] = "x"; pkg[0] = "y"; priv[0] = "z"; }
    void w7() { twice[0] = "1"; twice[1] = "2"; }
    void w8() { String[] local = viaLocal; local[0] = "v"; }
    void w9() { this.viaThis[0] = "t"; }
    void w10() { lists[0] = new ArrayList<>(); }
    static void w11() { staticStrings[1] = "q"; }
}
