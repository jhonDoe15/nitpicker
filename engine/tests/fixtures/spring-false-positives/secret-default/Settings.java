package shop;

import org.springframework.beans.factory.annotation.Value;
import org.springframework.boot.context.properties.ConfigurationProperties;
import org.springframework.boot.context.properties.bind.DefaultValue;
import org.springframework.core.env.Environment;

class Settings {
    @Value("${client.use-credentials:false}")
    boolean useCredentials;

    @Value("${client.require.secret:true}")
    Boolean requireSecret;

    @Value("${session.max-token:100}")
    int maxToken;

    @Value("${session.other-token:100}")
    Long otherToken;

    @Value("${client.send-credentials:TRUE}")
    String sendCredentials;

    @Value("${db.password:12345}") // reported
    String password;

    @Value("${api.secret:changeme}") // reported
    char[] secret;

    void set(@Value("${client.use-token:false}") boolean useToken, @Value("${client.token:abc}") String token) {} // reported

    void read(Environment environment) {
        environment.getProperty("client.use-credentials", "false");
    }

    @Value("${api.secret:changeme}") // reported
    int setSecret(String secret) {
        return 0;
    }

    record Bound(@DefaultValue("false") boolean useCredentials, @DefaultValue("x1y2") String apiKey) {} // reported

    @ConfigurationProperties("client")
    static class Client {
        private String useCredentials = "false";
        private String clientSecret = "changeme"; // reported
    }
}
