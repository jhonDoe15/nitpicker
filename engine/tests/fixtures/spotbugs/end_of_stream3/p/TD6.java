package p; import java.io.*;
public class TD6 {
int c(FileInputStream in, int x) throws IOException { int r = in.read(); byte b = (byte) r; if (x > 0) { r = 5; } else { r = 6; } return b == -1 ? r : 1; }
}
