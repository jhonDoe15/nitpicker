package p;

import java.security.MessageDigest;
import java.util.UUID;

class Hashes {
  byte[] cacheKey(String query) throws Exception {
    return MessageDigest.getInstance("MD5").digest(query.getBytes());
  }

  int shardFor(String customerId) throws Exception {
    return MessageDigest.getInstance("SHA-1").digest(customerId.getBytes())[0];
  }

  UUID idOf(String name) throws Exception {
    return UUID.nameUUIDFromBytes(MessageDigest.getInstance("MD5").digest(name.getBytes()));
  }

  byte[] cacheKeyOfSecret(String clientSecret) throws Exception {
    return MessageDigest.getInstance("MD5").digest(clientSecret.getBytes());
  }

  byte[] shardByPassword(User user) throws Exception {
    return MessageDigest.getInstance("MD5").digest(user.getPassword().getBytes());
  }

  byte[] stored(String value) throws Exception {
    return MessageDigest.getInstance("MD5").digest(value.getBytes());
  }

  interface User {
    String getPassword();
  }
}
