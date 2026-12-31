import java.util.*;
import javax.crypto.*;
import javax.naming.*;
import javax.naming.directory.*;
import javax.servlet.http.*;
import com.fasterxml.jackson.annotation.*;
import com.fasterxml.jackson.databind.*;
import org.springframework.web.servlet.config.annotation.*;
public class Settings {
    void t1() throws Exception { Cipher.getInstance("DESede/ECB/PKCS5Padding"); }
    void t2() throws Exception { Cipher.getInstance("DESede"); }
    void t3() throws Exception { KeyGenerator.getInstance("DESede"); }
    void t4() throws Exception { Cipher.getInstance("desede"); }
    void t5() throws Exception { Cipher.getInstance("TripleDES"); }
    void t6() throws Exception { Cipher.getInstance("DESedeWrap"); }
    void t7() throws Exception { KeyGenerator.getInstance("desede/x"); }
    void t8() throws Exception { SecretKeyFactory.getInstance("DESede"); }
    void t9() throws Exception { KeyGenerator.getInstance("DESede", "SunJCE"); Cipher.getInstance("DESede/CBC/NoPadding", "SunJCE"); }
    void l1(Hashtable<Object, Object> e) { e.put(Context.SECURITY_AUTHENTICATION, "none"); }
    void l2(TreeMap<Object, Object> e) { e.put(Context.SECURITY_AUTHENTICATION, "none"); }
    void l3(Map<Object, Object> e) { e.putIfAbsent(Context.SECURITY_AUTHENTICATION, "none"); }
    void l4(InitialDirContext e) throws Exception { e.addToEnvironment(Context.SECURITY_AUTHENTICATION, "none"); }
    void l5(DirContext e) throws Exception { e.addToEnvironment(Context.SECURITY_AUTHENTICATION, "none"); }
    void l6(InitialContext e) throws Exception { e.addToEnvironment(Context.SECURITY_AUTHENTICATION, "none"); }
    void l8(boolean q) { Map<String, String> m = new HashMap<>(); m.put(Context.SECURITY_AUTHENTICATION, q ? "none" : "simple"); }
    void l9() { Map<String, String> m = new HashMap<>(); m.put(Context.SECURITY_AUTHENTICATION, "None"); m.put("java.naming.security.authentication ", "none"); }
    void m1(My e) { e.put(Context.SECURITY_AUTHENTICATION, "none"); }
    static class My extends HashMap<String, String> { void a() { put(Context.SECURITY_AUTHENTICATION, "none"); super.put(Context.SECURITY_AUTHENTICATION, "none"); } }
    void m2(Map<Object, Object> e) { put(Context.SECURITY_AUTHENTICATION, "none"); }
    void put(String a, String b) { }
    void m3() { Map<String, String> m = Map.of(Context.SECURITY_AUTHENTICATION, "none"); }
    void m4(Map<Object, Object> m) {
        m.put(
            Context.SECURITY_AUTHENTICATION,
            "none");
    }
    static final String NONE = "none"; static String none = "none";
    void m5(Map<Object, Object> m) { m.put(Context.SECURITY_AUTHENTICATION, NONE); }
    void m6(Map<Object, Object> m) { m.put(Context.SECURITY_AUTHENTICATION, none); }
    void m7(Dictionary<Object, Object> m) { m.put(Context.SECURITY_AUTHENTICATION, "none"); }
    void c1(CorsRegistry r) { r.addMapping("/**").allowedOrigins("*"); }
    void c2(CorsRegistry r) { r.addMapping("/**").allowedOrigins("http://a"); }
    void c3(CorsRegistry r) { r.addMapping("/**").allowedOrigins("http://a", "*"); }
    void c4(CorsRegistry r) { r.addMapping("/**").allowedOriginPatterns("*"); }
    void c5(CorsRegistration r) { r.allowedOrigins("*").allowedMethods("*"); }
    void c6(CorsRegistration r, String o) { r.allowedOrigins(o); }
    void c7(CorsRegistration r) { String[] o = {"*"}; r.allowedOrigins(o); }
    void c8(CorsRegistry r) { r.addMapping("/**"); }
    void c9(CorsRegistration r, HttpServletRequest q) { r.allowedOrigins(q.getHeader("a")); }
    void d1(CorsRegistration r) { r.allowedOrigins("null"); r.allowedOrigins("http://*.a"); }
    @org.springframework.web.bind.annotation.CrossOrigin("*") public void d3() { }
    @org.springframework.web.bind.annotation.CrossOrigin public void d4() { }
    void d5(org.springframework.web.cors.CorsConfiguration c) { c.addAllowedOrigin("*"); c.setAllowedOrigins(List.of("*")); }
    void j1(ObjectMapper m) { m.enableDefaultTyping(); m.enableDefaultTyping(); }
    void j4(ObjectMapper m) { m.activateDefaultTyping(m); }
    void j2(My2 m) { m.enableDefaultTyping(); }
    static class My2 extends ObjectMapper { My2() { enableDefaultTyping(); super.enableDefaultTyping(); } }
    void j3(ObjectMapper m) { m
        .enableDefaultTyping(
        ); }
    @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) int p6, p7;
    @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS, include = JsonTypeInfo.As.PROPERTY, property = "x") static List<String> p8;
    @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) byte[][] p9;
    @com.fasterxml.jackson.annotation.JsonTypeInfo(use = com.fasterxml.jackson.annotation.JsonTypeInfo.Id.CLASS) final int q1 = 3;
    @JsonTypeInfo(use = JsonTypeInfo.Id.CUSTOM) Object q2;
    @JsonTypeInfo(use = JsonTypeInfo.Id.NONE) Object q3;
    @JsonTypeInfo(property = "a", use = JsonTypeInfo.Id.CLASS) Object q4;
    record R(@JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) Object a) { }
    class In { @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) Map.Entry<String, String> a; }
    @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) @Deprecated Object q5;
}
