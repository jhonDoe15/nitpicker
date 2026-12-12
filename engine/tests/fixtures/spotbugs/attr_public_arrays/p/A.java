package p;
import java.util.*;
public class A {
    public int[] ints = new int[3];
    public final int[] finalInts = new int[3];
    public static int[] staticInts = new int[3];
    public static final int[] staticFinalInts = new int[3];
    public String[] strings = new String[2];
    public final Object[] objects = new Object[2];
    public int[][] grid = new int[2][2];
    public byte[] bytes = new byte[4];
    public final List<String> list = new ArrayList<>();
    public List<String> plainList = new ArrayList<>();
    public static final List<String> staticList = new ArrayList<>();
    public final Map<String, String> map = new HashMap<>();
    public final Date date = new Date();
    public final StringBuilder builder = new StringBuilder();
    public final Set<Integer> set = new HashSet<>();
    public final Collection<String> coll = new ArrayList<>();
    public final ArrayList<String> arrayList = new ArrayList<>();
    void writeArrays() {
        ints[0] = 1;
        finalInts[1] = 2;
        staticInts[0] = 3;
        staticFinalInts[0] = 4;
        strings[0] = "a";
        objects[1] = "b";
        grid[0][1] = 5;
        bytes[2] = 6;
    }
    void mutate() {
        list.add("x");
        plainList.add("y");
        staticList.add("z");
        map.put("k", "v");
        date.setTime(1L);
        builder.append("q");
        set.add(1);
        coll.add("c");
        arrayList.add("d");
    }
    void clear() { list.clear(); map.clear(); }
    void sortIt() { Arrays.sort(ints); Arrays.fill(finalInts, 0); }
}
