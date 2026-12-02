package p; import java.io.*;
public final class TA5 {
static final FileInputStream IN = open(); static FileInputStream open() { return null; }
private final int n = ((byte) IN.read()) == -1 ? 1 : 0;
public TA5() throws IOException { }
public int n() { return n; }
}
