package p; import java.io.*;
public class TC5 {
int c(FileInputStream in, boolean f) throws IOException { int r = in.read(); byte b = (byte) r; if (f) { r = 5; } return b == -1 ? r : 1; }
}
