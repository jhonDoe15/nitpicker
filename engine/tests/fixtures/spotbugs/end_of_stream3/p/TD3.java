package p; import java.io.*;
public class TD3 {
int c(FileInputStream in, int x) throws IOException { int r = in.read(); byte b = (byte) r; try { System.out.print(x); if (x > 1) { r = 5; } System.out.print(x); } catch (RuntimeException e) { return b == -1 ? r : 0; } return r; }
}
