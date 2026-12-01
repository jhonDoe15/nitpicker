package p; import java.io.*;
public class TC1 {
int c(FileInputStream in, int k) throws IOException { int r = in.read(); byte b = (byte) r; int n = 0; while (k-- > 0) { if (b == -1) n++; r = 7; } return n + r; }
}
