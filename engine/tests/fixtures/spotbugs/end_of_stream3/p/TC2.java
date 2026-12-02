package p; import java.io.*;
public class TC2 {
int c(FileInputStream in, int k) throws IOException { int r = in.read(); byte b = (byte) r; int n = 0; for (int i = 0; i < k; i++) { if (b == -1) n++; r = 7; } return n + r; }
}
