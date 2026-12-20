package main

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"

	"github.com/GopeedLab/gopeed/cmd/gopeed/internal/result"
	"github.com/GopeedLab/gopeed/pkg/base"
	"github.com/GopeedLab/gopeed/pkg/download"
	"github.com/GopeedLab/gopeed/pkg/protocol/http"
)

var errStopPrinting = errors.New("printer stopped consuming events")

type downloadTarget struct {
	request   *base.Request
	resolveID string
	options   base.Options
}

func downloadTargets(d *download.Downloader, req *base.Request, cmd commandOptions, dir string) ([]downloadTarget, error) {
	extra := http.OptsExtra{Connections: cmd.connections}
	if cmd.checksum != "" {
		extra.Checksum = &http.ChecksumOption{Algorithm: cmd.checksumAlgo, Expected: cmd.checksum}
	}
	opts := base.Options{Path: dir, Extra: extra}
	return []downloadTarget{{request: req, options: opts}}, nil
}

func runDownload(d *download.Downloader, req *base.Request, cmd commandOptions, progress func(result.Progress) bool) (result.Download, error) {
	var receipt result.Download
	outputDir, err := filepath.Abs(cmd.dir)
	if err != nil {
		return receipt, err
	}
	targets, err := downloadTargets(d, req, cmd, outputDir)
	if err != nil {
		return receipt, err
	}

	// Register before creating even the first task. A local Blob may finish before
	// CreateDirect returns its ID. Buffer completions until submission finishes.
	done := make(chan *download.Event, len(targets))
	updates := make(chan string, len(targets))
	stopped := make(chan struct{})
	defer close(stopped)
	d.Listener(func(e *download.Event) {
		switch e.Key {
		case download.EventKeyProgress:
			// A later snapshot supersedes a missed update. Never block the engine
			// on terminal rendering or call RuntimeStatus while it holds task locks.
			select {
			case updates <- e.Task.ID:
			default:
			}
		case download.EventKeyFinally:
			select {
			case done <- e:
			case <-stopped:
			}
		}
	})

	pending := make(map[string]int, len(targets))
	var failures []error
	taskProgress := make([]result.Progress, len(targets))
	report := func(i int, phase result.ProgressState) bool {
		p := taskProgress[i]
		p.State = phase
		if snapshot, err := d.RuntimeStatus(p.TaskID); err == nil {
			p.Downloaded, p.Total, p.Speed = snapshot.Downloaded, snapshot.Total, snapshot.Speed
		}
		return progress(p)
	}
	for i, target := range targets {
		var id string
		if target.resolveID != "" {
			id, err = d.CreateWithOptions(target.resolveID, &target.options)
		} else {
			id, err = d.CreateDirect(target.request, &target.options)
		}
		if err != nil {
			failures = append(failures, err)
			continue
		}
		pending[id] = i
		name := target.options.Name
		if name == "" {
			name = req.URL
		}
		taskProgress[i] = result.Progress{TaskID: id, TaskCount: len(targets), Name: name, State: result.Running}
		if !progress(taskProgress[i]) {
			return receipt, errStopPrinting
		}
	}

	files := make([][]result.File, len(targets))
	for len(pending) > 0 {
		select {
		case e := <-done:
			i, ok := pending[e.Task.ID]
			if !ok {
				continue
			}
			delete(pending, e.Task.ID)
			taskErr := e.Err
			phase := result.Completed
			if taskErr == nil {
				files[i], taskErr = savedFiles(e.Task, outputDir)
			}
			if taskErr != nil {
				phase = result.Failed
				if len(targets) > 1 {
					taskErr = fmt.Errorf("%s: %w", e.Task.Name(), taskErr)
				}
				failures = append(failures, taskErr)
			}
			if !report(i, phase) {
				return receipt, errStopPrinting
			}
		case id := <-updates:
			if i, active := pending[id]; active {
				if !report(i, result.Running) {
					return receipt, errStopPrinting
				}
			}
		}
	}
	if err := errors.Join(failures...); err != nil {
		return receipt, err
	}
	receipt.Directory = cmd.dir
	receipt.Status = "completed"
	for _, group := range files {
		receipt.Files = append(receipt.Files, group...)
	}
	return receipt, nil
}

func savedFiles(task *download.Task, outputDir string) ([]result.File, error) {
	meta := task.Meta
	if meta.Res == nil || len(meta.Res.Files) == 0 {
		return nil, errors.New("completed task has no file metadata")
	}
	var files []result.File
	// A multi-file protocol task may carry an explicit selection.
	opts := *meta.Opts
	opts.InitSelectFiles(len(meta.Res.Files))
	for _, index := range opts.SelectFiles {
		if index < 0 || index >= len(meta.Res.Files) {
			return nil, fmt.Errorf("invalid completed file index %d", index)
		}
		var path string
		if meta.Res.Name == "" {
			path = meta.SingleFilepath()
		} else {
			file := meta.Res.Files[index]
			path = filepath.Join(meta.FolderPath(), file.Path, file.Name)
		}
		path = filepath.Clean(path)
		info, err := os.Stat(path)
		if err != nil {
			return nil, err
		}
		file := result.File{Path: path, Size: info.Size()}
		if rel, err := filepath.Rel(outputDir, path); err == nil && filepath.IsLocal(rel) {
			file.RelativePath = filepath.ToSlash(rel)
		}
		files = append(files, file)
	}
	return files, nil
}
