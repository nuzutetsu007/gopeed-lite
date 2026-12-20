package download

import (
	"testing"
	"time"

	"github.com/GopeedLab/gopeed/pkg/base"
)

func waitForTaskTerminal(t *testing.T, downloader *Downloader, id string, timeout time.Duration) {
	t.Helper()
	doneCh := make(chan error, 1)
	downloader.Listener(func(event *Event) {
		if event.Task == nil || event.Task.ID != id {
			return
		}
		if event.Key == EventKeyDone || event.Key == EventKeyError {
			select {
			case doneCh <- event.Err:
			default:
			}
		}
	})

	deadline := time.Now().Add(timeout)
	for time.Now().Before(deadline) {
		task := downloader.GetTask(id)
		if task != nil {
			switch task.Status {
			case base.DownloadStatusDone:
				return
			case base.DownloadStatusError:
				select {
				case err := <-doneCh:
					if err == nil {
						t.Fatalf("task %s ended with error status", id)
					}
					t.Fatal(err)
				default:
					t.Fatalf("task %s ended with error status", id)
				}
			}
		}
		select {
		case err := <-doneCh:
			if err != nil {
				t.Fatal(err)
			}
			return
		case <-time.After(10 * time.Millisecond):
		}
	}

	select {
	case err := <-doneCh:
		if err != nil {
			t.Fatal(err)
		}
	case <-time.After(timeout):
		task := downloader.GetTask(id)
		if task == nil {
			t.Fatalf("timeout waiting for task %s: task not found", id)
		}
		t.Fatalf("timeout waiting for task %s: status=%s downloaded=%d total=%d", id, task.Status, task.Progress.Downloaded, task.Meta.Res.Size)
	}
}

func waitForTaskStatus(t *testing.T, downloader *Downloader, id string, status base.Status, timeout time.Duration) {
	t.Helper()
	deadline := time.Now().Add(timeout)
	for time.Now().Before(deadline) {
		task := downloader.GetTask(id)
		if task != nil && downloader.taskStatus(task) == status {
			if status != base.DownloadStatusDone {
				return
			}
			if _, watching := downloader.watchedTasks.Load(id); !watching {
				return
			}
		}
		time.Sleep(10 * time.Millisecond)
	}
	task := downloader.GetTask(id)
	if task == nil {
		t.Fatalf("timeout waiting for task %s status %s: task not found", id, status)
	}
	snapshot, err := downloader.RuntimeStatus(id)
	t.Fatalf("timeout waiting for task %s status %s: got %+v, error=%v", id, status, snapshot, err)
}
