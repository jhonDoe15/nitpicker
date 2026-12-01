package p;
import java.util.*;
import java.util.concurrent.*;
import java.util.stream.*;
public class Shapes {
    protected static int[] protOpenAbroad = {1};
    protected static int protStoredAbroad = 1;
    protected static final Hashtable<String, String> protTableAbroad = new Hashtable<>();
    protected static List<String> protListStoredAbroad = new ArrayList<>();
    protected static int protPlainOpenAbroad = 1;
    // stored in this class, read from another package
    public static int[] arrStoredSelfAbroad = {1};
    public static int plainStoredSelfAbroad = 1;
    public static List<String> listStoredSelfAbroad = new ArrayList<>();
    public static Hashtable<String, String> tableStoredSelfAbroad = new Hashtable<>();
    public static int[] arrStoredSelfSame = {1};
    public static Hashtable<String, String> tableStoredSelfSame = new Hashtable<>();
    public static List<String> listStoredSelfSame = new ArrayList<>();
    public static int[] noInitSelfAbroad;
    public static int[] noInitSame;
    public static int noInitPlain;
    public static final List<String> blockAbroad;
    public static final int[] blockArrAbroad;
    static {
        blockAbroad = new ArrayList<>();
        blockArrAbroad = new int[] {1};
    }
    // more collection shapes, all final, read from another package
    public static final Map<String, String> linkedMap = new LinkedHashMap<>();
    public static final Set<String> linkedSet = new LinkedHashSet<>();
    public static final Set<String> treeSet = new TreeSet<>();
    public static final List<String> vector = new Vector<>();
    public static final List<String> stack = new Stack<>();
    public static final Queue<String> priority = new PriorityQueue<>();
    public static final Map<String, String> identity = new IdentityHashMap<>();
    public static final Map<String, String> weak = new WeakHashMap<>();
    public static final List<String> cow = new CopyOnWriteArrayList<>();
    public static final Map<String, String> skip = new ConcurrentSkipListMap<>();
    public static final List<String> synced = Collections.synchronizedList(new ArrayList<>());
    public static final List<String> single = Collections.singletonList("a");
    public static final Map<String, String> emptyMap = Collections.emptyMap();
    public static final List<String> copies = Collections.nCopies(2, "a");
    public static final List<String> streamed = Stream.of("a").collect(Collectors.toList());
    public static final List<String> streamedList = Stream.of("a").toList();
    public static final List<String> copyOf = new ArrayList<>(List.of("a"));
    public static final List<String> copyOfImmutable = List.copyOf(new ArrayList<>());
    public static final List<String> anon = new ArrayList<String>() {};
    public static final Map<String, String> brace = new HashMap<String, String>() {{ put("a", "b"); }};
    public static final List<String> asListArr = Arrays.asList(new String[] {"a"});
    public static final List<String> ternary = Boolean.getBoolean("p.flag") ? new ArrayList<>() : new LinkedList<>();
    public static final Iterable<String> iter = new ArrayList<>();
    public static final Properties props = new Properties();
    public static final Vector<String> vectorTyped = new Vector<>();
    public static final Map<String, List<String>> nested = new HashMap<>();
    public static final BitSet bits = new BitSet();
    public static final EnumSet<Mode> modes = EnumSet.noneOf(Mode.class);
    public static final Map<Mode, String> enumMap = new EnumMap<>(Mode.class);
    public static final ArrayList<String>[] arrayOfLists = null;
    // twice with an object, a collection and a table
    public static Object twiceObj;
    public static List<String> twiceList;
    public static String twiceString;
    static {
        twiceObj = new Object();
        twiceObj = new Object();
        twiceList = new ArrayList<>();
        twiceList = new ArrayList<>();
        twiceString = "a";
        twiceString = "b";
    }
    // read by the same package only
    public static final Map<String, String> linkedMapSame = new LinkedHashMap<>();
    public static final Deque<String> dequeSame = new ArrayDeque<>();
    public static final List<String> asListSame = Arrays.asList("a");
    public static final List<String> bothSame = new ArrayList<>();
    public static final List<String> asListBoth = Arrays.asList("a");
    public static final Properties propsSame = new Properties();
    public enum Mode { A, B }
    int use() {
        arrStoredSelfSame = new int[] {2};
        tableStoredSelfSame = new Hashtable<>();
        listStoredSelfSame = new ArrayList<>();
        noInitSame = new int[] {1};
        noInitPlain = 3;
        arrStoredSelfAbroad = new int[] {2};
        plainStoredSelfAbroad = 3;
        listStoredSelfAbroad = new ArrayList<>();
        tableStoredSelfAbroad = new Hashtable<>();
        noInitSelfAbroad = new int[] {1};
        return arrStoredSelfSame.length + tableStoredSelfSame.size() + listStoredSelfSame.size() + noInitSame.length
            + linkedMapSame.size() + dequeSame.size() + asListSame.size() + bothSame.size() + asListBoth.size() + propsSame.size()
            + noInitPlain;
    }
}
