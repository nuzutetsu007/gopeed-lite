package main

import (
	"flag"
	"fmt"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"syscall"

	"github.com/GopeedLab/gopeed/pkg/rest"
	"github.com/GopeedLab/gopeed/pkg/rest/model"
)

// defaultStorageDir follows the XDG base directory convention on desktop.
func defaultStorageDir() string {
	if dir := os.Getenv("XDG_DATA_HOME"); dir != "" {
		return filepath.Join(dir, "gopeed")
	}
	if home, err := os.UserHomeDir(); err == nil {
		return filepath.Join(home, ".local", "share", "gopeed")
	}
	return "./storage"
}

func main() {
	address := flag.String("address", "127.0.0.1:0", "Listen address")
	storageDir := flag.String("storage-dir", defaultStorageDir(), "Storage directory")
	tempDir := flag.String("temp-dir", "", "Temporary directory")
	mcpEnable := flag.Bool("mcp-enable", false, "Enable MCP endpoint")
	flag.Parse()

	if err := os.MkdirAll(*storageDir, 0o755); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}

	cfg := &model.StartConfig{
		Network:        "tcp",
		Address:        *address,
		Storage:        model.StorageBolt,
		StorageDir:     *storageDir,
		TempDir:        *tempDir,
		MCPEnable:      *mcpEnable,
		ProductionMode: true,
		WebEnable:      false,
	}
	srv, listener, err := rest.BuildServer(cfg)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}

	// Seed the default download directory and built-in categories on first run.
	downloadCfg, err := rest.Downloader.GetConfig()
	if err != nil {
		listener.Close()
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	if rest.Downloader.IsFirstLoad() {
		if downloadCfg.DownloadDir == "" {
			if home, err := os.UserHomeDir(); err == nil {
				downloadCfg.DownloadDir = filepath.Join(home, "Downloads")
			}
		}
		downloadCfg.Init()
		_ = rest.Downloader.PutConfig(downloadCfg)
	}

	sigs := make(chan os.Signal, 1)
	signal.Notify(sigs, syscall.SIGINT, syscall.SIGTERM)
	go func() {
		<-sigs
		_ = rest.Downloader.Close()
		os.Exit(0)
	}()

	fmt.Printf("GOPEED_LISTENING %s\n", listener.Addr().String())
	_ = os.Stdout.Sync()
	if err := srv.Serve(listener); err != nil && err != http.ErrServerClosed {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
