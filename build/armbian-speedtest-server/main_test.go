package main

import (
	"bytes"
	"io"
	"net/http"
	"net/http/httptest"
	"testing"
)

func TestLatency(t *testing.T) {
	srv := httptest.NewServer(handler())
	defer srv.Close()
	resp, err := http.Get(srv.URL + "/latency")
	if err != nil {
		t.Fatal(err)
	}
	resp.Body.Close()
	if resp.StatusCode != http.StatusNoContent {
		t.Fatalf("status %d, want 204", resp.StatusCode)
	}
}

func TestDown(t *testing.T) {
	srv := httptest.NewServer(handler())
	defer srv.Close()
	for size := range downloadSizes {
		resp, err := http.Get(srv.URL + "/down?bytes=" + itoa(size))
		if err != nil {
			t.Fatal(err)
		}
		n, _ := io.Copy(io.Discard, resp.Body)
		resp.Body.Close()
		if resp.StatusCode != http.StatusOK || n != size {
			t.Fatalf("size %d: status %d, got %d bytes", size, resp.StatusCode, n)
		}
	}
	for _, q := range []string{"", "?bytes=5", "?bytes=x", "?bytes=134217728"} {
		resp, err := http.Get(srv.URL + "/down" + q)
		if err != nil {
			t.Fatal(err)
		}
		resp.Body.Close()
		if resp.StatusCode != http.StatusBadRequest {
			t.Fatalf("%q: status %d, want 400", q, resp.StatusCode)
		}
	}
}

func TestUpload(t *testing.T) {
	srv := httptest.NewServer(handler())
	defer srv.Close()
	body := bytes.Repeat([]byte{0}, 1<<20)
	resp, err := http.Post(srv.URL+"/upload", "application/octet-stream", bytes.NewReader(body))
	if err != nil {
		t.Fatal(err)
	}
	got, _ := io.ReadAll(resp.Body)
	resp.Body.Close()
	if resp.StatusCode != http.StatusOK || string(got) != `{"acceptedBytes":1048576}` {
		t.Fatalf("status %d, body %s", resp.StatusCode, got)
	}
	big := &io.LimitedReader{R: zeroReader{}, N: maxUpload + 1}
	req, _ := http.NewRequest(http.MethodPost, srv.URL+"/upload", big)
	req.ContentLength = maxUpload + 1
	resp, err = http.DefaultClient.Do(req)
	if err == nil {
		resp.Body.Close()
		if resp.StatusCode != http.StatusRequestEntityTooLarge {
			t.Fatalf("too large: status %d, want 413", resp.StatusCode)
		}
	}
}

func TestMethods(t *testing.T) {
	srv := httptest.NewServer(handler())
	defer srv.Close()
	resp, err := http.Post(srv.URL+"/latency", "text/plain", nil)
	if err != nil {
		t.Fatal(err)
	}
	resp.Body.Close()
	if resp.StatusCode != http.StatusMethodNotAllowed {
		t.Fatalf("status %d, want 405", resp.StatusCode)
	}
}

type zeroReader struct{}

func (zeroReader) Read(p []byte) (int, error) {
	for i := range p {
		p[i] = 0
	}
	return len(p), nil
}

func itoa(n int64) string { return string(appendInt(nil, n)) }

func appendInt(b []byte, n int64) []byte {
	if n >= 10 {
		b = appendInt(b, n/10)
	}
	return append(b, byte('0'+n%10))
}
