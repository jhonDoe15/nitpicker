package sa;

import java.net.http.HttpClient;

public class Base {
    protected static final HttpClient SHARED = HttpClient.newHttpClient();
}
