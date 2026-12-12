package p;
public class Q {
    static final String DEF = "def";
    String password;
    String pwd;
    static String staticPassword;
    boolean f1() { return password.equals("x"); }
    boolean f2() { return "x".equals(pwd); }
    boolean f3() { return staticPassword.equals("x"); }
    boolean p1(String passwd) { return passwd.equals("x"); }
    boolean p2(String pass) { return pass.equals("x"); }
    boolean p3(String PASSWORD) { return PASSWORD.equals("x"); }
    boolean p4(String userPassword) { return userPassword.equals("x"); }
    boolean p5(String newPwd) { return newPwd.equals("x"); }
    boolean p6(String psw) { return psw.equals("x"); }
    boolean p7(String secret) { return secret.equals("x"); }
    boolean p8(String passphrase) { return passphrase.equals("x"); }
    boolean p9(String pwdHash) { return pwdHash.equals("x"); }
    boolean q1(String password) { return password.equals(""); }
    boolean q2(String password) { return password.equals(DEF); }
    boolean q3(String password) { return password.equals(null); }
    boolean q4(Object password) { return password.equals("x"); }
    boolean q5(char[] password) { return java.util.Arrays.equals(password, "x".toCharArray()); }
    boolean q6(String password, String other) { return password.equals(other); }
    boolean q7(String password) { return password.trim().equals("x"); }
    boolean q8() { return getPassword().equals("x"); }
    String getPassword() { return password; }
    boolean q9(String password) { return ("x" + "y").equals(password); }
    boolean r1(String password) { String c = "x"; return password.equals(c); }
    boolean r2(String password) { return password.equals("a") || password.equals("b"); }
    boolean r3(StringBuilder password) { return password.equals("x"); }
    boolean r4(String password) { return password.equals(String.valueOf(1)); }
    boolean r5(String password) { return !password.equals("x"); }
    boolean r6(String password) { boolean b = password.equals("x"); return b; }
    boolean r7(String a, String password) { return a.equals(password); }
    boolean r8(String password) { return password.toString().equals("x"); }
    boolean r9(String myPassword) { return myPassword.equals("x"); }
    boolean s1(String PWD) { return PWD.equals("x"); }
    boolean s2(String Password) { return Password.equals("x"); }
    boolean s3(String passwordConfirm) { return passwordConfirm.equals("x"); }
    boolean s4(String password) { return "x".equals(password.trim()); }
    boolean s5(String password) { Runnable r = () -> password.equals("x"); r.run(); return true; }
}
