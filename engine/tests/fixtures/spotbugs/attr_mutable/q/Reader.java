package q;
import p.Consts;
import p.Holder;
public class Reader extends Holder {
    int read() {
        int n = Holder.arrAbroad[0] + Holder.arrEmptyAbroad.length + Holder.arrProtAbroad.length;
        n += Holder.plainStoredAbroad + Holder.arrStoredAbroad[0] + Holder.listStoredAbroad.size();
        n += Holder.arrOpenAbroad[0] + Holder.tableOpenAbroad.size() + Holder.tableFinalAbroad.size() + Holder.twiceAbroad;
        n += Holder.listAbroad.size() + Holder.mapAbroad.size() + Holder.setAbroad.size() + Holder.linkedAbroad.size() + Holder.treeAbroad.size();
        n += Holder.asListAbroad.size() + Holder.unmodListAbroad.size() + Holder.unmodMapAbroad.size() + Holder.emptyListAbroad.size();
        n += Holder.listOfAbroad.size() + Holder.mapOfAbroad.size() + Holder.setOfAbroad.size() + Holder.unmodSetAbroad.size();
        n += Holder.collAbroad.size() + Holder.typedAbroad.size() + Holder.objAbroad.hashCode() + Holder.factoryAbroad.size();
        n += Holder.builderAbroad.length() + Holder.dequeAbroad.size() + Holder.concAbroad.size();
        n += Holder.listOpenAbroad.size();
        n += Holder.Inner.arrAbroad[0] + Holder.Inner.listAbroad.size() + Holder.Inner.arrOpenAbroad[0] + Holder.Inner.plainOpenAbroad;
        n += ProtInner.arrAbroad[0] + ProtInner.listAbroad.size();
        n += Consts.ARR_ABROAD[0] + Consts.LIST_ABROAD.size() + Consts.TABLE_ABROAD.size() + Consts.OBJ_ABROAD.hashCode() + Consts.Nested.DEEP_ABROAD[0];
        return n;
    }
    void write() {
        Holder.plainStoredAbroad = 3;
        Holder.arrStoredAbroad = new int[] {3};
        Holder.listStoredAbroad = new java.util.ArrayList<>();
    }
}
