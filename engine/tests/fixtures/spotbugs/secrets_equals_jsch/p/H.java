package p;
import com.jcraft.jsch.*;
public class H {
    static final String PW = "hunter2";
    void jsch(JSch j, String host) {
        Session s = j.getSession("u", host, 22);
        s.setPassword("s3cret");
        s.setPassword(PW);
        s.setPassword("bytes".getBytes());
        s.setPassword(host);
        j.addIdentity("key", "phrase");
        j.addIdentity("key", "phrase".getBytes());
        j.addIdentity("key", "pub", "phrase".getBytes());
    }
    boolean eq(String password, String token, String other) {
        boolean a = password.equals("letmein");
        boolean b = "letmein".equals(password);
        boolean c = token.equals("abc");
        boolean d = other.equals("abc");
        boolean e = password.equalsIgnoreCase("x");
        boolean f = password.contentEquals("y");
        boolean g = java.util.Objects.equals(password, "z");
        String pwd = other;
        boolean h = pwd.equals("q");
        return a && b && c && d && e && f && g && h;
    }
    String secretKey;
    boolean fieldEq() { return secretKey.equals("sk"); }
    boolean compare(String passwd) { return passwd.compareTo("aa") == 0; }
}
