package play.api.mvc; public interface Results { Status Ok(); class Status extends Result { public Result apply(Object content, play.api.http.Writeable w){return null;} } }
