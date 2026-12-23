package shop;

import org.springframework.security.config.Customizer;
import org.springframework.security.config.web.server.ServerHttpSecurity;
import org.springframework.security.web.server.SecurityWebFilterChain;

class Chains {
    SecurityWebFilterChain jwt(ServerHttpSecurity http) {
        return http.csrf(ServerHttpSecurity.CsrfSpec::disable)
            .oauth2ResourceServer(o -> o.jwt(Customizer.withDefaults()))
            .build();
    }

    SecurityWebFilterChain resolver(ServerHttpSecurity http, Resolver resolver) {
        return http.csrf(ServerHttpSecurity.CsrfSpec::disable)
            .oauth2ResourceServer(o -> o.authenticationManagerResolver(resolver))
            .build();
    }

    SecurityWebFilterChain split(ServerHttpSecurity http) {
        http.csrf(csrf -> csrf.disable());
        http.httpBasic(ServerHttpSecurity.HttpBasicSpec::disable);
        http.formLogin(form -> form.disable());
        http.oauth2ResourceServer(o -> o.opaqueToken(Customizer.withDefaults()));
        return http.build();
    }

    SecurityWebFilterChain login(ServerHttpSecurity http) {
        return http.csrf(ServerHttpSecurity.CsrfSpec::disable) // reported
            .oauth2Login(Customizer.withDefaults())
            .oauth2ResourceServer(o -> o.jwt(Customizer.withDefaults()))
            .build();
    }
}
