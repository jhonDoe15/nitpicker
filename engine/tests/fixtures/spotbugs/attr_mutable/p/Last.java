package p;
import java.util.*;
public class Last {
    public static final Hashtable<String, String> tableMade = make();
    public static final int[] arrMade = made();
    public static int[] emptyOpenAbroad = {};
    public static int[] emptyStoredAbroad = {};
    public static final Hashtable<String, String> tableLocal;
    static {
        Hashtable<String, String> t = new Hashtable<>();
        tableLocal = t;
    }
    static Hashtable<String, String> make() { return new Hashtable<>(); }
    static int[] made() { return new int[] {1}; }
    public interface Inside { int[] SAME = {1}; }
    static int use() { return Inside.SAME.length; }
}
