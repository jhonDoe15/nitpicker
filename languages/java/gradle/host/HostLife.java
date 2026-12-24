package nitpicker.host;

record HostLife(HostFiles files, long owner, Runnable stop) {
  boolean isWanted() {
    return ProcessHandle.of(owner).filter(ProcessHandle::isAlive).isPresent()
        && files.directoryExists();
  }

  void end() {
    endAfter(() -> {});
  }

  void endAfter(Runnable lastReply) {
    files.delete();
    lastReply.run();
    stop.run();
  }
}
