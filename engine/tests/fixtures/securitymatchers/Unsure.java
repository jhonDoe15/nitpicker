class Unsure {
    static final String PATH = "/**";

    void branches(HttpSecurity http) throws Exception {
        http.authorizeHttpRequests(auth -> {
            if (dev) auth.requestMatchers("/**").permitAll();
            else auth.requestMatchers("/admin").hasRole("ADMIN");
            switch (profile) {
                case "a" -> auth.requestMatchers("/s/**").permitAll();
                default -> auth.requestMatchers("/s/x").denyAll();
            }
            try {
                auth.requestMatchers("/t/**").permitAll();
            } catch (Exception e) {
                auth.requestMatchers("/t/x").denyAll();
            }
        });
    }

    void registries() {
        publicRegistry().requestMatchers("/**").permitAll();
        adminRegistry().requestMatchers("/admin").denyAll();
        var r = first.authorizeHttpRequests();
        r.requestMatchers("/**").permitAll();
        r = second.authorizeHttpRequests();
        r.requestMatchers("/x").denyAll();
    }

    void unknown(HttpSecurity http, Env env) throws Exception {
        String PATH = env.path();
        http.authorizeHttpRequests(auth -> auth
                .requestMatchers(env.read().method(), "/m/**").permitAll()
                .requestMatchers(env.write().method(), "/m/**").authenticated()
                .requestMatchers("/files/*").permitAll()
                .requestMatchers("/files/{*path}").authenticated()
                .requestMatchers(PATH).permitAll()
                .requestMatchers("/z").denyAll()
                .requestMatchers("/a/**").hasRole("ADMIN")
                .requestMatchers("/a/b").hasAuthority(AuthoritiesConstants.ADMIN)
                .requestMatchers("/a/c").hasRole(ADMIN_ROLE)
                .requestMatchers("/a/d").access("hasRole('ADMIN')")
                .requestMatchers("/a/e").hasAuthority("ADMIN")
                .requestMatchers("/b/**").authenticated()
                .requestMatchers("/b/c").access("isAuthenticated()"));
    }

    void trailing(HttpSecurity http) throws Exception {
        http.authorizeRequests().antMatchers("/admin").permitAll().mvcMatchers("/admin").hasRole("ADMIN");
    }
}
