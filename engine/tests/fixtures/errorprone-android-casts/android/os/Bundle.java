package android.os;

import java.io.Serializable;

public class Bundle {
  public Serializable getSerializable(String key) {
    return null;
  }

  public <T extends Serializable> T getSerializable(String key, Class<T> type) {
    return null;
  }

  public Object get(String key) {
    return null;
  }
}
