package two; import java.io.*;
class G0 {
 String h; String m() throws Exception { if (h == null) { OutputStream out = new ByteArrayOutputStream(); try { out.flush(); } catch (IOException e) { return ""; } h = out.toString(); } return h; }
}
