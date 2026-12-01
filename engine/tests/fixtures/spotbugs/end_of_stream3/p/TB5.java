package p; import java.io.*;
public class TB5 {
int c(FileInputStream in, int k) throws IOException { int r = in.read(); int n = 0; do { if ((byte) r == -1) n++; r = 7; } while (n < k); return n; }
}
