package main

import (
	"errors"
	"os"
	"sync"
)

var errEmpty = errors.New("nothing to read")

type index struct {
	mutex sync.Mutex
	names map[string]string
	sizes map[string]int
}

func newIndexOf(files []string) *index {
	found := &index{names: map[string]string{}, sizes: map[string]int{}}
	for _, file := range files {
		found.sizes[file] = len(file)
	}
	return found
}

func (i *index) add(file, name string) {
	i.mutex.Lock()
	defer i.mutex.Unlock()
	i.names[file] = name
}

func main() {
	if len(os.Args) == 1 {
		panic(errEmpty)
	}
	found := newIndexOf(os.Args[1:])
	files := make(chan string, len(os.Args))
	for _, file := range os.Args[1:] {
		files <- file
	}
	close(files)
	for file := range files {
		found.add(file, file)
	}
}
