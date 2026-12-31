package com.fasterxml.jackson.databind;

public class ObjectMapper {
    public ObjectMapper enableDefaultTyping() { return this; }
    public ObjectMapper enableDefaultTyping(DefaultTyping typing) { return this; }
    public ObjectMapper activateDefaultTyping(Object validator) { return this; }
    public enum DefaultTyping { NON_FINAL }
}
