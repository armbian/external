// armbian-speedtest-server answers the network speed test client of the
// Armbian desktop (omarchy-speedtest). Run it behind a TLS web server.
//
//	GET  /latency        204, no body
//	GET  /down?bytes=N   200, exactly N zero bytes; N is one of downloadSizes
//	POST /upload         200, {"acceptedBytes":N}; up to maxUpload bytes
package main

import (
	"flag"
	"fmt"
	"io"
	"log"
	"net/http"
	"os"
	"strconv"
	"time"
)

const maxUpload = 64 << 20

// The client asks for these download sizes only.
var downloadSizes = map[int64]bool{64 << 10: true, 1 << 20: true, 8 << 20: true, 32 << 20: true, 64 << 20: true}

var zeros = make([]byte, 64<<10)

func latency(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodGet && r.Method != http.MethodHead {
		w.Header().Set("Allow", "GET, HEAD")
		http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
		return
	}
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(http.StatusNoContent)
}

func down(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodGet {
		w.Header().Set("Allow", "GET")
		http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
		return
	}
	size, err := strconv.ParseInt(r.URL.Query().Get("bytes"), 10, 64)
	if err != nil || !downloadSizes[size] {
		http.Error(w, "bytes: 65536, 1048576, 8388608, 33554432 or 67108864", http.StatusBadRequest)
		return
	}
	h := w.Header()
	h.Set("Cache-Control", "no-store")
	h.Set("Content-Type", "application/octet-stream")
	h.Set("Content-Length", strconv.FormatInt(size, 10))
	// nginx: do not buffer the stream.
	h.Set("X-Accel-Buffering", "no")
	w.WriteHeader(http.StatusOK)
	for left := size; left > 0; {
		n := int64(len(zeros))
		if left < n {
			n = left
		}
		if _, err := w.Write(zeros[:n]); err != nil {
			return
		}
		left -= n
	}
}

func upload(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		w.Header().Set("Allow", "POST")
		http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
		return
	}
	if r.ContentLength > maxUpload {
		http.Error(w, "upload too large", http.StatusRequestEntityTooLarge)
		return
	}
	n, err := io.Copy(io.Discard, http.MaxBytesReader(w, r.Body, maxUpload))
	if err != nil {
		http.Error(w, "upload failed", http.StatusBadRequest)
		return
	}
	w.Header().Set("Cache-Control", "no-store")
	w.Header().Set("Content-Type", "application/json")
	fmt.Fprintf(w, "{\"acceptedBytes\":%d}", n)
}

func handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("/latency", latency)
	mux.HandleFunc("/down", down)
	mux.HandleFunc("/upload", upload)
	return mux
}

func main() {
	listen := flag.String("listen", "127.0.0.1:8085", "address to listen on")
	version := flag.Bool("version", false, "print the version")
	flag.Parse()
	if *version {
		fmt.Println(Version)
		os.Exit(0)
	}
	srv := &http.Server{
		Addr:              *listen,
		Handler:           handler(),
		ReadHeaderTimeout: 10 * time.Second,
		// A 64 MiB transfer on a slow link: allow one minute.
		ReadTimeout:  60 * time.Second,
		WriteTimeout: 60 * time.Second,
		IdleTimeout:  120 * time.Second,
	}
	log.Printf("armbian-speedtest-server %s on %s", Version, *listen)
	log.Fatal(srv.ListenAndServe())
}

// Version is set at build time.
var Version = "dev"
