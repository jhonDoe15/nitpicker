import java.nio.file.*;
import org.apache.commons.io.*;

class Concepts {
    String host = "a";
    String field = host.split(":")[0];
    static { String authority = ""; authority.split(":"); }
    void a(String host, String serverHost, java.net.URI uri, Req r, String other) {
        host.split(":");
        this.host.split(":", 2);
        serverHost.split(":", 2, 3);
        uri.getAuthority().split(":");
        uri.getRawAuthority(1).split(":");
        r.getHeader("Host").split(":");
        r.getFirst("x-forwarded-host", "d").split(":");
        r.getHeader(name("Host")).split(":");
        r.getHeaderString(":authority").subSequence(0, r.getHeaderString(":authority").indexOf(":"));
        host.substring(0, host.indexOf(":"));
        this.host.substring(0, host.indexOf(":"));
        host.substring(host.indexOf(":") + 1);
        host.substring(0, other.indexOf(":"));
        host.substring(0, indexOf(":"));
        host.substring(0, host.indexOf(':'));
        other.split(":");
        hosts[0].split(":");
        split(":");
        Runnable x = () -> host.split(":");
        Runnable y = () -> { host.split(":"); };
    }
    void guarded(String host) {
        host.split(":");
        new Object() { String s = "]"; };
    }
    void b(Path p, java.io.InputStream in) throws Exception {
        Files.readString(p).split("\n");
        Files.readString(p).trim().indexOf("\n");
        Files.readString(p).trim().strip().indexOf("\n");
        Files.readString(p).trim(1).indexOf("\n");
        new String(Files.readAllBytes(p)).lastIndexOf("\n");
        new String(in.readBytes(), "u").split("\n");
        IOUtils.toString(in).split("\n");
        IOUtils.toString(in, "u").split("\n");
        Other.toString(in).split("\n");
        Files.readString(p).split("\n", 2);
        Files.readString(p).indexOf("\n", 2);
        Files.readString(p).split("\\n");
        String text = Files.readString(p);
        text.split("\n");
        var stripped = Files.readString(p).strip();
        stripped.split("\n");
        String again = text.trim();
        again.split("\n");
        String once = Files.readString(p);
        once = once + "";
        once.split("\n");
        String[] arr = {Files.readString(p)};
        this.text.split("\n");
        for (String each = Files.readString(p); ; ) each.split("\n");
    }
    void c(Path p) throws Exception {
        String t = Files.readString(p);
        t.split("\n");
        t = "";
    }
    void d(Path p) throws Exception {
        Files.readString(p).split("\n");
        String s = "\\r?";
    }
    void e(Path p) throws Exception {
        {
            String t = Files.readString(p);
            t.split("\n");
        }
        {
            String t = "x";
            t.split("\n");
        }
        Runnable r = () -> t.split("\n");
    }
    void suppressed(String host) throws Exception {
        host.split(":"); // NOPMD
    }
    @SuppressWarnings("PMD.HostPortColonSplit")
    void annotated(String host) {
        host.split(":");
    }
    void getters() {
        getAuthority().split(":");
        getRawAuthority().substring(0, getRawAuthority().indexOf(":"));
    }
    void anonymousLocal(Path p) throws Exception {
        String text = "a";
        text = text + "b";
        new Object() {
            void x() throws Exception { String text = Files.readString(p); }
        };
        text.split("\n");
    }
    void lambdaLocal(Path p) throws Exception {
        cache = "x";
        Runnable r = () -> { String cache = Files.readString(p); };
        cache.split("\n");
    }
}
