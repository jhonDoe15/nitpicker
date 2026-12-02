package p; import java.io.*;
public class TC3 {
int c(FileInputStream in, int k) throws IOException { int r = in.read(); byte b = (byte) r; int n = 0; do { if (b == -1) n++; r = 7; } while (n < k); return n + r; }
}
