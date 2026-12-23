package shop;

import java.time.Clock;
import okhttp3.OkHttpClient;

public class Owns {
    private final Clock clock = Clock.systemUTC();
    private final OkHttpClient http;

    public Owns(String url) {
        this.http = new OkHttpClient();
    }

    long now() {
        return System.currentTimeMillis();
    }

    Object call() {
        return new OkHttpClient();
    }
}
