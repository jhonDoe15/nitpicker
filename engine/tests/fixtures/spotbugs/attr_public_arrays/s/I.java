package s;
public interface I { String[] SHARED = new String[1]; static void w() { SHARED[0] = "i"; } default void d() { SHARED[0] = "d"; } }
