package p;
import java.util.*;
public interface Consts {
    int[] ARR_SAME = {1};
    int[] ARR_ABROAD = {1};
    int[] ARR_UNREAD = {1};
    List<String> LIST_SAME = new ArrayList<>();
    List<String> LIST_ABROAD = new ArrayList<>();
    Hashtable<String, String> TABLE_ABROAD = new Hashtable<>();
    Object OBJ_ABROAD = new Object();
    interface Nested {
        int[] DEEP_ABROAD = {1};
    }
    class Impl {
        int use() { return ARR_SAME[0] + LIST_SAME.size() + Holder.arrUnread.length; }
    }
}
