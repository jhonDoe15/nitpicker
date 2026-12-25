package main

import (
	"os"
	"sync"
)

type registry struct {
	mutex sync.Mutex
	seen  map[string]string // want map-only-grows
}

type marker interface {
	mark(name string)
}

var shared marker = &registry{seen: map[string]string{}}

func (r *registry) mark(name string) {
	r.mutex.Lock()
	defer r.mutex.Unlock()
	r.seen[name] = name
}

func main() {
	for _, name := range os.Args {
		shared.mark(name)
	}
}
