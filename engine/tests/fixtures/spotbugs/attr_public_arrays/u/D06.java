package u;
public class D06 { public String[] f = new String[1]; D06() { Runnable r = () -> f[0] = "a"; r.run(); } }
