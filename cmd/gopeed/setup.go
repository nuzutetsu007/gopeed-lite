package main

import (
	"fmt"
	"io"
	"net/url"

	"github.com/GopeedLab/gopeed/pkg/base"
	"github.com/GopeedLab/gopeed/pkg/download"
	"github.com/rs/zerolog"
)

func newDownloader(cmd commandOptions, coreLogs io.Writer) (*download.Downloader, error) {
	d := download.NewDownloader(&download.DownloaderConfig{})
	writer := zerolog.ConsoleWriter{Out: coreLogs, TimeFormat: "2006-01-02 15:04:05", NoColor: true}
	d.Logger.Logger = d.Logger.Output(writer)
	if err := d.Setup(); err != nil {
		return nil, err
	}
	if cmd.proxy != nil {
		config, err := d.GetConfig()
		if err == nil {
			config.Proxy = cmd.proxy
			err = d.PutConfig(config)
		}
		if err != nil {
			d.Close()
			return nil, err
		}
	}
	return d, nil
}

func parseProxy(raw string) (*base.DownloaderProxyConfig, error) {
	u, err := url.Parse(raw)
	if err != nil || u.Hostname() == "" || (u.Path != "" && u.Path != "/") || u.RawQuery != "" || u.Fragment != "" {
		return nil, fmt.Errorf("--proxy requires a proxy URL with a host")
	}
	switch u.Scheme {
	case "http", "https", "socks5", "socks5h":
	default:
		return nil, fmt.Errorf("--proxy supports http, https, socks5 and socks5h")
	}
	cfg := &base.DownloaderProxyConfig{Enable: true, Scheme: u.Scheme, Host: u.Host}
	if u.User != nil {
		cfg.Usr = u.User.Username()
		cfg.Pwd, _ = u.User.Password()
		if cfg.Usr == "" || cfg.Pwd == "" {
			return nil, fmt.Errorf("--proxy authentication requires both username and password")
		}
	}
	return cfg, nil
}
