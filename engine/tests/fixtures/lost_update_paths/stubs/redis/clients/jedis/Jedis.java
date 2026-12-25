package redis.clients.jedis;

import redis.clients.jedis.params.SetParams;

public class Jedis {
    public String get(String key) {
        return key;
    }

    public String set(String key, String value, SetParams parameters) {
        return value;
    }

    public Object eval(String script) {
        return script;
    }
}
