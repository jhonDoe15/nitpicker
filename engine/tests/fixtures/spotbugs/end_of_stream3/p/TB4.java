package p; import java.io.*;
public class TB4 {
int c(FileInputStream in, int k) throws IOException { int r = in.read(); int n = 0; for (int i = 0; i < k; i++) { if ((byte) r == -1) n++; r = 7; } return n; }
}
