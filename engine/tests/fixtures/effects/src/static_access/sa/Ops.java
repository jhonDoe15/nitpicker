package sa;

public final class Ops {
    public interface Op {
        void run(Store store) throws Exception;
    }

    public static final Op OP = store -> store.wipe();

    public interface TableOp {
        void run(Table table) throws Exception;
    }

    public static final TableOp TABLE = table -> table.clear();

    private Ops() {}
}
