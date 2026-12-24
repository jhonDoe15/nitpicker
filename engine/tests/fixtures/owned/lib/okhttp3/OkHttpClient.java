package okhttp3;

public class OkHttpClient {
    public static class Builder {
        public Builder followRedirects(boolean follow) {
            return this;
        }

        public OkHttpClient build() {
            return new OkHttpClient();
        }
    }
}
