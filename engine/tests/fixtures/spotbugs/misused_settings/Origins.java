import org.springframework.web.servlet.config.annotation.*;
public class Origins {
    void a1(CorsRegistration r) { r.allowedOrigins("*"); }
    void a2(CorsRegistration r) { r.allowedOrigins("*").allowedHeaders("a"); }
    void a3(CorsRegistration r) { r.allowedHeaders("a").allowedOrigins("*"); }
    void a4(CorsRegistration r) { r.allowedMethods("*"); r.allowedOrigins("*"); }
    void a5(CorsRegistration r) { r.allowedOrigins("*"); r.allowedOrigins("*"); }
    void a6(CorsRegistration r) { System.out.println(); r.allowedOrigins("*"); }
    void a7(CorsRegistration r) { r.allowedOrigins("*", "b"); }
    void a8(CorsRegistration r) { r.allowedOrigins("b", "c", "*"); }
    void a9(CorsRegistration r) { r.allowedOrigins("b", "*", "c"); }
    void b1(CorsRegistry r) {
        r.addMapping("/**")
            .allowedOrigins("*")
            .allowedMethods("GET");
    }
    void b2(CorsRegistry r) { CorsRegistration c = r.addMapping("/a"); c.allowedOrigins("*"); }
    static final String ALL = "*";
    void b3(CorsRegistry r) { r.addMapping("/a").allowedOrigins(ALL); }
    void b4(CorsRegistry r) { r.addMapping("/a").allowedOrigins(new String[] {"*"}); }
    void b5(CorsRegistry r) { r.addMapping("/a").allowedOrigins(java.util.List.of("*").toArray(new String[0])); }
}
