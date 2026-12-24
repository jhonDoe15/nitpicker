import static org.springframework.http.HttpMethod.GET;

class Reported {
    static final String API = "/api";
    static final String[] OPEN = {"/docs/**", "/health"};

    void chain(HttpSecurity http) throws Exception {
        http.authorizeHttpRequests(auth -> auth
                .requestMatchers(API + "/**").permitAll()
                .requestMatchers("/api/admin/**").hasRole("ADMIN")
                .requestMatchers(GET, API + "/users/{id}").authenticated()
                .anyRequest().denyAll());
    }

    void constants(HttpSecurity http) throws Exception {
        http.authorizeRequests()
                .antMatchers(OPEN).permitAll()
                .antMatchers("/docs/internal").authenticated()
                .antMatchers(HttpMethod.GET, "/orders/*").hasRole("USER")
                .antMatchers(HttpMethod.GET, "/orders/all").hasRole("ADMIN");
    }

    void reactive(ServerHttpSecurity http) {
        http.authorizeExchange(exchange -> {
            exchange.pathMatchers("/a/**").authenticated();
            exchange.pathMatchers("/a/b").permitAll();
        });
    }
}
