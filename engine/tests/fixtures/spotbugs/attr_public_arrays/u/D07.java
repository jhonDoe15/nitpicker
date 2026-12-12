package u;
public class D07 { public String[] f = new String[1]; void init() { Runnable r = () -> f[0] = "a"; r.run(); } }
