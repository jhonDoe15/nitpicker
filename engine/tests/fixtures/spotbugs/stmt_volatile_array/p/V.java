package p;

public class V {
    private volatile int[] privInit = new int[3];
    private volatile int[] privNoInit;
    volatile int[] pkgInit = new int[3];
    volatile int[] pkgNoInit;
    public volatile int[] pubInit = new int[3];
    protected volatile int[] protInit = new int[3];
    private static volatile int[] staticInit = new int[3];
    private volatile Object[] objInit = new Object[3];
    private volatile int declared[] = new int[3];
    private volatile int[][] gridInit = new int[2][2];
    private volatile int[] later;
    private volatile int[] plainInit = new int[3];
    private volatile String[] strings;
    private int[] nonVolatile = new int[3];

    V() {
        later = new int[3];
        strings = new String[1];
    }

    int use() {
        privNoInit[0] = 1;
        pkgNoInit[0] = 1;
        return privInit[0] + pkgInit[0] + pubInit[0] + protInit[0] + staticInit[0] + objInit.length + declared[0] + gridInit[0][0] + later[0] + plainInit.length + strings.length + nonVolatile[0];
    }
}
