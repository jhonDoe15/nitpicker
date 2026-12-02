package p;
import java.util.*;
public interface Face {
    Hashtable<String, String> TABLE_SAME = new Hashtable<>();
    Object OBJ_SAME = new Object();
    Map<String, String> MAP_ABROAD = new HashMap<>();
    int[] EMPTY_ABROAD = {};
    Properties PROPS_ABROAD = new Properties();
    List<String> LIST_OF_ABROAD = List.of("a");
    List<String> AS_LIST_SAME = Arrays.asList("a");
    class User { int use() { return TABLE_SAME.size() + OBJ_SAME.hashCode() + AS_LIST_SAME.size(); } }
}
