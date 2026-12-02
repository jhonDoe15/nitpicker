package q;
import p.Face;
import p.Shapes;
import p.Table;
public class ShapesReader extends Shapes {
    int read() {
        int n = protOpenAbroad[0] + protStoredAbroad + protTableAbroad.size() + protListStoredAbroad.size() + protPlainOpenAbroad;
        n += arrStoredSelfAbroad[0] + plainStoredSelfAbroad + listStoredSelfAbroad.size() + tableStoredSelfAbroad.size() + noInitSelfAbroad.length;
        n += blockAbroad.size() + blockArrAbroad.length;
        n += linkedMap.size() + linkedSet.size() + treeSet.size() + vector.size() + stack.size() + priority.size() + identity.size() + weak.size();
        n += cow.size() + skip.size() + synced.size() + single.size() + emptyMap.size() + copies.size() + streamed.size() + streamedList.size();
        n += copyOf.size() + copyOfImmutable.size() + anon.size() + brace.size() + asListArr.size() + ternary.size() + iter.iterator().hashCode();
        n += props.size() + vectorTyped.size() + nested.size() + bits.size() + modes.size() + enumMap.size() + arrayOfLists.length;
        n += twiceObj.hashCode() + twiceList.size() + twiceString.length() + asListBoth.size() + bothSame.size();
        n += Face.MAP_ABROAD.size() + Face.EMPTY_ABROAD.length + Face.PROPS_ABROAD.size() + Face.LIST_OF_ABROAD.size();
        n += Table.NAMES.size() + Table.CODES[0];
        return n;
    }
    void write() {
        protStoredAbroad = 3;
        protListStoredAbroad = new java.util.ArrayList<>();
    }
}
