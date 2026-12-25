package main

import (
	"net/http"
	"sync"
)

type visits struct {
	mutex sync.Mutex
	seen  map[string]string // want map-only-grows
}

func (v *visits) ServeHTTP(writer http.ResponseWriter, request *http.Request) {
	v.mutex.Lock()
	defer v.mutex.Unlock()
	v.seen[request.RemoteAddr] = request.URL.Path
	writer.WriteHeader(http.StatusOK)
}

func main() {
	server := &http.Server{Handler: &visits{seen: map[string]string{}}, ReadHeaderTimeout: 1}
	if err := server.ListenAndServe(); err != nil {
		panic(err)
	}
}
