package p;

import org.asynchttpclient.AsyncHttpClient;
import play.libs.WS;

class Waited {
    Object play(String url) throws Exception {
        return WS.url(url).getAsync().get();
    }

    Object playLocal(String url) throws Exception {
        java.util.concurrent.Future<Object> response = WS.url(url).postAsync();
        return response.get();
    }

    Object asyncClient(AsyncHttpClient client, String url) throws Exception {
        return client.prepareGet(url).execute().get();
    }

    Object disabled(String url) throws Exception {
        return WS.url(url).timeout("0s").getAsync().get(); // reported
    }

    Object switchedOff(String url) throws Exception {
        return WS.url(url).setTimeout(-1).getAsync().get(); // reported
    }

    Object computed(AsyncHttpClient client, String url, int millis) throws Exception {
        return client.prepareGet(url).setRequestTimeout(millis).execute().get(); // reported
    }

    Object unknownClient(Jobs jobs) throws Exception {
        return jobs.getAsync().get(); // reported
    }

    interface Jobs {
        java.util.concurrent.Future<Object> getAsync();
    }
}
