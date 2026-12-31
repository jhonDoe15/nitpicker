package q;
import p.Odd;
public class OddReader extends Odd {
    int read() {
        int n = Odd.strsAbroad.length + protIntAbroad.length + Odd.matAbroad.length + Odd.nullStrs.length + Odd.nullInts.length;
        n += Odd.objs.length + Odd.sized.length + Odd.sizedZero.length + Odd.zeroInit.length + Odd.arrTwice.length + Odd.tableTwice.size();
        n += Odd.tableAsMap.size() + Odd.propsAsTable.size() + Odd.named.size() + Odd.namedVector.size() + Odd.mixedFirst.size() + Odd.mixedLast.size();
        n += Odd.filled.size() + Odd.variable.size() + Odd.hashSet.size() + Odd.view.size() + Odd.openObjStoredAbroad.size();
        n += Odd.objStoredAbroad.hashCode() + Odd.strStoredAbroad.length();
        return n;
    }
    void write() {
        Odd.openObjStoredAbroad = new java.util.ArrayList<>();
        Odd.objStoredAbroad = "x";
        Odd.strStoredAbroad = "y";
    }
}
