package p;
import java.util.Map;
public class U {
    boolean a1(String password) { return password.toLowerCase().equals("x"); }
    boolean a2(String password) { return password.substring(1).equals("x"); }
    boolean a3(String password) { return password.concat("a").equals("x"); }
    boolean a4(String password) { return password.intern().equals("x"); }
    boolean b1(String password) { return String.valueOf(password).equals("x"); }
    boolean b2(int passwordLen) { return String.valueOf(passwordLen).equals("x"); }
    boolean b3(String password) { return java.util.Objects.toString(password).equals("x"); }
    boolean b4(Map<String, String> m, String passwordKey) { return m.get(passwordKey).equals("x"); }
    boolean b5(int pwdCount) { return Integer.toString(pwdCount).equals("x"); }
    boolean b6(String password) { return "a".concat(password).equals("x"); }
    boolean b8(String password) { return String.format("%s", password).equals("x"); }
    boolean b9(String password) { return String.join(",", password).equals("x"); }
    boolean c1(String password) { return ("a" + password).equals("x"); }
    boolean c2(int passwordLen) { return ("" + passwordLen).equals("x"); }
    boolean c3(Map<String, String> m, String pwd) { return m.containsKey(pwd) == "x".equals("y"); }
    boolean c4(StringBuilder password) { return password.toString().equals("x"); }
    boolean c5(String password) { return password.replace('a', 'b').equals("x"); }
    boolean c6(String password) { return password.split(",")[0].equals("x"); }
    boolean c8(Object password) { return ((String) password).equals("x"); }
    boolean c9(String password) { return password.strip().equals("x"); }
}
