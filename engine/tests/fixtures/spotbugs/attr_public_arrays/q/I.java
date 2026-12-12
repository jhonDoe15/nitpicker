package q;
public interface I { int[] SHARED = new int[1]; java.util.List<String> L = new java.util.ArrayList<>(); static void w() { SHARED[0] = 1; L.add("i"); } }
