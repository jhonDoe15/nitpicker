package p;
import java.util.*;
public class Odd {
    public static final String[] strsAbroad = {"a"};
    protected static final int[] protIntAbroad = {1};
    public static final int[][] matAbroad = {{1}};
    public static final String[] nullStrs = null;
    public static final int[] nullInts = null;
    public static final Object[] objs = new Object[2];
    public static final int[] sized = new int[3];
    public static final int[] sizedZero = new int[0];
    public static final int[] zeroInit = new int[] {};
    public static int[] arrTwice;
    public static int[] arrTwiceSame;
    public static Hashtable<String, String> tableTwice;
    public static Hashtable<String, String> tableTwiceSame;
    public static final Map<String, String> tableAsMap = new Hashtable<>();
    public static final Hashtable<Object, Object> propsAsTable = new Properties();
    public static final List<String> named = new MyList();
    public static final List<String> namedVector = new MyVector();
    public static final List<String> mixedFirst = ThreadLocalRandomHolder.flag() ? new ArrayList<>() : List.of();
    public static final List<String> mixedLast = ThreadLocalRandomHolder.flag() ? List.of() : new ArrayList<>();
    public static final List<String> filled;
    public static final List<String> variable;
    public static final Set<String> hashSet = new HashSet<>(Arrays.asList("a"));
    public static final Collection<String> view = new HashMap<String, String>().values();
    public static final Object objSame = new ArrayList<String>();
    public static List<String> openObjStoredAbroad;
    public static Object objStoredAbroad = new Object();
    public static String strStoredAbroad = "a";
    public static int[] arrOpenSameRead = {1};
    public static int sameOnly = 1;
    static {
        arrTwice = new int[] {1};
        arrTwice = new int[] {2};
        arrTwiceSame = new int[] {1};
        arrTwiceSame = new int[] {2};
        tableTwice = new Hashtable<>();
        tableTwice = new Hashtable<>();
        tableTwiceSame = new Hashtable<>();
        tableTwiceSame = new Hashtable<>();
        List<String> tmp = new ArrayList<>();
        tmp.add("a");
        filled = tmp;
        variable = tmp;
    }
    static int use() { return arrTwiceSame.length + tableTwiceSame.size() + objSame.hashCode() + arrOpenSameRead.length + sameOnly; }
    static class MyList extends ArrayList<String> {}
    static class MyVector extends Vector<String> {}
    static class ThreadLocalRandomHolder { static boolean flag() { return true; } }
}
