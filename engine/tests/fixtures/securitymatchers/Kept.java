import static org.springframework.http.HttpMethod.DELETE;
import static org.springframework.http.HttpMethod.POST;

class Kept {
    void narrowFirst(HttpSecurity http) throws Exception {
        http.authorizeHttpRequests(auth -> auth
                .requestMatchers("/api/admin/**").hasRole("ADMIN")
                .requestMatchers("/api/**").permitAll());
    }

    void methods(HttpSecurity http) throws Exception {
        http.authorizeHttpRequests(auth -> auth
                .requestMatchers(POST, "/entries/**").hasAuthority("edit")
                .requestMatchers(DELETE, "/entries/**").hasAuthority("delete")
                .requestMatchers(HttpMethod.GET, "/entries/**").permitAll()
                .requestMatchers("/entries/**").authenticated());
    }

    void sameAccess(HttpSecurity http) throws Exception {
        http.authorizeHttpRequests(auth -> auth
                .requestMatchers("/x/**").hasRole("ADMIN")
                .requestMatchers("/x/y").hasAuthority("ROLE_ADMIN")
                .requestMatchers("/z/**").hasAuthority(Role.OWNER.name())
                .requestMatchers("/z/y").hasAuthority("OWNER"));
    }

    void profile(HttpSecurity http) throws Exception {
        http.authorizeHttpRequests(auth -> {
            if (open) {
                auth.requestMatchers("/**").permitAll();
                return;
            }
            auth.requestMatchers("/admin").authenticated();
        });
    }

    void separateChains(HttpSecurity http) throws Exception {
        http.securityMatcher("/api/**").authorizeHttpRequests(auth -> auth.requestMatchers("/**").permitAll());
        http.authorizeHttpRequests(auth -> auth.requestMatchers("/admin").authenticated());
    }

    void notCovered(HttpSecurity http, String base) throws Exception {
        http.authorizeHttpRequests(auth -> auth
                .requestMatchers("/*").permitAll()
                .requestMatchers("/a/b").authenticated()
                .requestMatchers("/files/*.css").permitAll()
                .requestMatchers("/files/site.css").authenticated()
                .requestMatchers("/admin/").permitAll()
                .requestMatchers("/admin/panel/**").authenticated()
                .requestMatchers(base + "/**").permitAll()
                .requestMatchers("/q/r").hasRole("ADMIN")
                .requestMatchers(new AntPathRequestMatcher("/r/**")).permitAll()
                .requestMatchers("/r/s").authenticated());
    }
}
