package com.jcraft.jsch;
public class JSch {
    public Session getSession(String user, String host, int port) { return new Session(); }
    public void addIdentity(String prvkey) {}
    public void addIdentity(String prvkey, String passphrase) {}
    public void addIdentity(String prvkey, byte[] passphrase) {}
    public void addIdentity(String prvkey, String pubkey, byte[] passphrase) {}
    public void addIdentity(String name, byte[] prvkey, byte[] pubkey, byte[] passphrase) {}
}
