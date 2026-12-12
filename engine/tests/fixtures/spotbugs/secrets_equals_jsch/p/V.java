package p;
import java.util.*;
public class V {
    boolean a1(char[] password) { return String.copyValueOf(password).equals("x"); }
    boolean a3(String password) { return Arrays.asList(password).get(0).equals("x"); }
    boolean a4(String password) { return Objects.requireNonNull(password).equals("x"); }
    boolean a5(String password) { return Optional.of(password).get().equals("x"); }
    boolean a6(char[] password) { return String.valueOf(password, 0, 1).equals("x"); }
    boolean a7(String password) { return Objects.toString(password, "d").equals("x"); }
    boolean a8(String password) { return new String(password).equals("x"); }
    boolean a9(char[] password) { return new String(password).equals("x"); }
    boolean b4(String password) { return java.net.URLEncoder.encode(password).equals("x"); }
    boolean b6(String password) { return Objects.toString(password).equals("x"); }
}
