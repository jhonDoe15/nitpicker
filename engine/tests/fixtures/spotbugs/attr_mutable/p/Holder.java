package p;
import java.util.*;
public class Holder {
    // final arrays
    public static final int[] arrSame = {1};
    public static final int[] arrAbroad = {1};
    public static final int[] arrUnread = {1};
    public static final int[] arrEmptyAbroad = {};
    protected static final String[] arrProtAbroad = {"a"};
    // non-final, stored outside the static initializer
    public static int plainStoredSame = 1;
    public static int plainStoredAbroad = 1;
    public static int[] arrStoredSame = {1};
    public static int[] arrStoredAbroad = {1};
    public static List<String> listStoredAbroad = new ArrayList<>();
    // non-final, never stored outside
    public static int[] arrOpenSame = {1};
    public static int[] arrOpenAbroad = {1};
    public static Hashtable<String, String> tableOpenSame = new Hashtable<>();
    public static Hashtable<String, String> tableOpenAbroad = new Hashtable<>();
    public static final Hashtable<String, String> tableFinalSame = new Hashtable<>();
    public static final Hashtable<String, String> tableFinalAbroad = new Hashtable<>();
    public static int twice;
    public static int twiceAbroad;
    static {
        twice = 1;
        twice = 2;
        twiceAbroad = 1;
        twiceAbroad = 2;
    }
    // final collections
    public static final List<String> listSame = new ArrayList<>();
    public static final List<String> listAbroad = new ArrayList<>();
    public static final Map<String, String> mapSame = new HashMap<>();
    public static final Map<String, String> mapAbroad = new HashMap<>();
    public static final Set<String> setAbroad = new HashSet<>();
    public static final List<String> linkedAbroad = new LinkedList<>();
    public static final Map<String, String> treeAbroad = new TreeMap<>();
    public static final List<String> asListAbroad = Arrays.asList("a", "b");
    public static final List<String> unmodListAbroad = Collections.unmodifiableList(new ArrayList<>());
    public static final Map<String, String> unmodMapAbroad = Collections.unmodifiableMap(new HashMap<>());
    public static final List<String> emptyListAbroad = Collections.emptyList();
    public static final List<String> listOfAbroad = List.of("a");
    public static final Map<String, String> mapOfAbroad = Map.of("a", "b");
    public static final Set<String> setOfAbroad = Set.of("a");
    public static final Set<String> unmodSetAbroad = Collections.unmodifiableSet(new HashSet<>());
    public static final List<String> listUnread = new ArrayList<>();
    protected static final List<String> listProtAbroad = new ArrayList<>();
    public static final Collection<String> collAbroad = new ArrayList<>();
    public static final ArrayList<String> typedAbroad = new ArrayList<>();
    public static final Object objAbroad = new ArrayList<String>();
    public static final List<String> factoryAbroad = make();
    public static final StringBuilder builderAbroad = new StringBuilder();
    public static final Deque<String> dequeAbroad = new ArrayDeque<>();
    public static final Map<String, String> concAbroad = new java.util.concurrent.ConcurrentHashMap<>();
    // non-final collections
    public static List<String> listOpenAbroad = new ArrayList<>();
    public static List<String> listOpenSame = new ArrayList<>();
    private static List<String> make() { return new ArrayList<>(); }

    // stores and reads in the same package
    static void use() {
        plainStoredSame = arrSame[0] + arrStoredSame[0] + arrOpenSame[0] + listSame.size() + mapSame.size()
            + tableOpenSame.size() + tableFinalSame.size() + twice + listOpenSame.size();
        plainStoredSame = 2;
        arrStoredSame = new int[] {2};
    }

    public static class Inner {
        public static final int[] arrAbroad = {1};
        public static final List<String> listAbroad = new ArrayList<>();
        public static int[] arrOpenAbroad = {1};
        public static int plainOpenAbroad = 1;
    }
    protected static class ProtInner {
        public static final int[] arrAbroad = {1};
        public static final List<String> listAbroad = new ArrayList<>();
    }
}
