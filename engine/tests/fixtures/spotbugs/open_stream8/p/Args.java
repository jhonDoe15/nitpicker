package p;

import java.io.*;
import java.util.*;

public class Args {
    static final String NAME = "data.bin";
    InputStream fld;
    static InputStream sfld;
    void argField() throws Exception { BufferedInputStream s = new BufferedInputStream(fld); s.hashCode(); }
    void argStatic() throws Exception { BufferedInputStream s = new BufferedInputStream(sfld); s.hashCode(); }
    void argSysIn() throws Exception { BufferedInputStream s = new BufferedInputStream(System.in); s.hashCode(); }
    void argLocalParam(InputStream in) throws Exception { InputStream g = in; BufferedInputStream s = new BufferedInputStream(g); s.hashCode(); }
    void argLocalCall(Process p) throws Exception { InputStream g = p.getInputStream(); BufferedInputStream s = new BufferedInputStream(g); s.hashCode(); }
    void argNull() throws Exception { BufferedInputStream s = new BufferedInputStream(null); s.hashCode(); }
    void argParamFirst(OutputStream o, Process p) throws Exception { PrintWriter s = new PrintWriter(new OutputStreamWriter(o), true); s.hashCode(); }
    void argSeq(InputStream i, Process p) throws Exception { SequenceInputStream s = new SequenceInputStream(i, p.getInputStream()); s.hashCode(); }
    void argSeq2(InputStream i, Process p) throws Exception { SequenceInputStream s = new SequenceInputStream(p.getInputStream(), i); s.hashCode(); }
    void argArrayElem(InputStream[] i) throws Exception { BufferedInputStream s = new BufferedInputStream(i[0]); s.hashCode(); }
    void argTernary(InputStream i, boolean k, String n) throws Exception { BufferedInputStream s = new BufferedInputStream(k ? i : null); s.hashCode(); }
    void argCastParam(Object i) throws Exception { BufferedInputStream s = new BufferedInputStream((InputStream) i); s.hashCode(); }
    void argGetter() throws Exception { BufferedInputStream s = new BufferedInputStream(getIn()); s.hashCode(); }
    InputStream getIn() { return null; }
    void argThisGetter(Args a) throws Exception { BufferedInputStream s = new BufferedInputStream(a.getIn()); s.hashCode(); }
    void argStaticCall() throws Exception { BufferedInputStream s = new BufferedInputStream(Args.make()); s.hashCode(); }
    static InputStream make() { return null; }
    void argOtherField(Args a) throws Exception { BufferedInputStream s = new BufferedInputStream(a.fld); s.hashCode(); }
    void argStringFile(String n) throws Exception { InputStreamReader s = new InputStreamReader(new FileInputStream(NAME), "UTF-8"); s.hashCode(); }
    void argNewMem() throws Exception { InputStreamReader s = new InputStreamReader(new ByteArrayInputStream(new byte[0])); s.hashCode(); }
    void argLocalMem() throws Exception { InputStream m = new ByteArrayInputStream(new byte[0]); BufferedInputStream s = new BufferedInputStream(m); s.hashCode(); }
    void inlineConsume(String n) throws Exception { Util.use(new FileInputStream(NAME)); }
    void inlineAdd(String n, List<Object> l) throws Exception { l.add(new FileInputStream(NAME)); }
    void inlineCtor(String n) throws Exception { new Scanner(new FileInputStream(NAME)).next(); }
    void inlineCallOnNew(String n) throws Exception { new FileInputStream(NAME).read(); }
    void inlineWrapRead(String n) throws Exception { new BufferedReader(new FileReader(NAME)).readLine(); }
    void inlineWrapClose(String n) throws Exception { new BufferedReader(new FileReader(NAME)).close(); }
    String inlineReturn(String n) throws Exception { return new BufferedReader(new FileReader(NAME)).readLine(); }
    void efor(String n, List<String> l) throws Exception { for (String x : l) { FileInputStream s = new FileInputStream(x); s.read(); } FileOutputStream t = new FileOutputStream(NAME); t.write(1); }
    void efor2(String n, List<String> l) throws Exception { for (String x : l) { FileInputStream s = new FileInputStream(x); s.read(); } FileInputStream t = new FileInputStream(NAME); t.read(); }
    void tryAfter(String n) throws Exception {
        try {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } catch (IOException e) {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
        FileInputStream c = new FileInputStream(NAME);
        c.read();
    }
    void tryAfterOnly(String n) throws Exception {
        try {
            n.length();
        } catch (RuntimeException e) {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
        FileInputStream c = new FileInputStream(NAME);
        c.read();
    }
    void doWhile(String n, int k) throws Exception {
        do {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } while (k-- > 0);
        FileInputStream c = new FileInputStream(NAME);
        c.read();
    }
    void whileLoop(String n, int k) throws Exception {
        FileInputStream c = new FileInputStream(NAME);
        c.read();
        while (k-- > 0) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        }
    }
    void clsRes(String n) throws Exception { InputStream s = Args.class.getResourceAsStream(NAME); s.read(); }
    void clsRes2(String n) throws Exception { InputStream s = getClass().getResourceAsStream(NAME); s.read(); }
    void clsRes3(String n) throws Exception { InputStream s = Thread.currentThread().getContextClassLoader().getResourceAsStream(NAME); s.read(); }
    void clsRes4(String n) throws Exception { InputStream s = ClassLoader.getSystemResourceAsStream(NAME); s.read(); }
    void clsRes5(String n) throws Exception { InputStream s = Args.class.getClassLoader().getResourceAsStream(NAME); s.read(); }
    void clsResClosed(String n) throws Exception { InputStream s = Args.class.getResourceAsStream(NAME); s.read(); s.close(); }
    void clsResWrapped(String n) throws Exception { Reader s = new InputStreamReader(Args.class.getResourceAsStream(NAME)); s.read(); }
    void clsResWrapped2(String n) throws Exception { Reader s = new InputStreamReader(Args.class.getResourceAsStream(NAME)); s.read(); s.close(); }
    void tcatchClose(String n) {
        FileInputStream s = null;
        try { s = new FileInputStream(NAME); s.read(); } catch (IOException e) { } finally { try { if (s != null) s.close(); } catch (IOException e) { } }
    }
    void twrTwo(String n) throws Exception { try (FileInputStream a = new FileInputStream(NAME); FileInputStream b = new FileInputStream(NAME)) { a.read(); } }
    void twrWrap(String n) throws Exception { try (BufferedReader a = new BufferedReader(new FileReader(NAME))) { a.read(); } }
    void twrInnerOnly(String n) throws Exception { FileReader f = new FileReader(NAME); try (BufferedReader a = new BufferedReader(f)) { a.read(); } }
    void twrLocal(String n) throws Exception { FileReader f = new FileReader(NAME); try (f) { f.read(); } }
    static class Util { static void use(Object o) {} }
}
