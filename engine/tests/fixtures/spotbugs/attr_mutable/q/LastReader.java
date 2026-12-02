package q;
import p.Last;
public class LastReader {
    int read() {
        Last.emptyStoredAbroad = new int[] {1};
        return Last.tableMade.size() + Last.arrMade.length + Last.emptyOpenAbroad.length + Last.tableLocal.size() + Last.emptyStoredAbroad.length;
    }
}
