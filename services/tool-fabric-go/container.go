package main

import (
	"context"
	"fmt"
	"net"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"time"
)

const (
	defaultCPUs        = "1.0"
	defaultPidsLimit   = 128
	defaultTmpfsSizeMB = 64
)

type ContainerConfig struct {
	Runtime       string // podman | docker
	ContainerName string
	Image         string
	Binary        string
	Args          []string
	MemoryMB      int
	CPUs          string
	PidsLimit     int
	TmpfsSizeMB   int
	EgressPolicy  string // scope_only | none
	ProxyURL      string
	WorkspaceRO   string // optional explicit read-only bind mount
}

func toolPackImage(category string) string {
	switch strings.ToLower(strings.TrimSpace(category)) {
	case "sast", "secrets":
		if v := strings.TrimSpace(os.Getenv("CRENEL_IMG_SAST_SECRETS")); v != "" {
			return v
		}
		return "crenel/sast-secrets:v4.0"
	case "cloud":
		if v := strings.TrimSpace(os.Getenv("CRENEL_IMG_CLOUD_IAC")); v != "" {
			return v
		}
		return "crenel/cloud-iac:v4.0"
	case "dfir", "binary":
		if v := strings.TrimSpace(os.Getenv("CRENEL_IMG_DFIR")); v != "" {
			return v
		}
		return "crenel/dfir:v4.0"
	default:
		if v := strings.TrimSpace(os.Getenv("CRENEL_IMG_WEB_RECON")); v != "" {
			return v
		}
		return "crenel/web-recon:v4.0"
	}
}

func containerProxyURL(runtime, proxyAddr string) string {
	_, port, err := net.SplitHostPort(proxyAddr)
	if err != nil {
		return "http://" + proxyAddr
	}
	if runtime == RuntimePodman {
		return "http://host.containers.internal:" + port
	}
	return "http://host.docker.internal:" + port
}

// buildContainerArgs constructs hardened rootless Podman/Docker arguments.
// No shell interpolation and zero ambient host mounts are permitted.
func buildContainerArgs(cfg ContainerConfig) []string {
	memMB := cfg.MemoryMB
	if memMB < minJobMemoryMB {
		memMB = defaultJobMemoryMB
	}
	if memMB > maxJobMemoryMB {
		memMB = maxJobMemoryMB
	}
	cpus := strings.TrimSpace(cfg.CPUs)
	if cpus == "" {
		cpus = defaultCPUs
	}
	pids := cfg.PidsLimit
	if pids <= 0 {
		pids = defaultPidsLimit
	}
	tmpfsMB := cfg.TmpfsSizeMB
	if tmpfsMB <= 0 {
		tmpfsMB = defaultTmpfsSizeMB
	}

	args := []string{
		"run",
		"--rm",
		"--read-only",
		"--cap-drop=ALL",
		"--security-opt=no-new-privileges",
		"--pids-limit", strconv.Itoa(pids),
		"--memory", fmt.Sprintf("%dm", memMB),
		"--cpus", cpus,
		"--tmpfs", fmt.Sprintf("/tmp:rw,noexec,nosuid,size=%dm", tmpfsMB),
		"--user", "65532:65532",
		"-e", "HOME=/tmp",
		"-e", "TMPDIR=/tmp",
	}

	if cfg.ContainerName != "" {
		args = append(args, "--name", cfg.ContainerName)
	}

	if cfg.EgressPolicy == EgressPolicyNone {
		args = append(args, "--network=none")
	} else {
		if cfg.Runtime == RuntimeDocker {
			args = append(args, "--add-host=host.docker.internal:host-gateway")
		} else if cfg.Runtime == RuntimePodman {
			args = append(args, "--add-host=host.containers.internal:host-gateway")
		}
		if cfg.ProxyURL != "" {
			args = append(args,
				"-e", "HTTP_PROXY="+cfg.ProxyURL,
				"-e", "HTTPS_PROXY="+cfg.ProxyURL,
				"-e", "http_proxy="+cfg.ProxyURL,
				"-e", "https_proxy="+cfg.ProxyURL,
				"-e", "NO_PROXY=",
				"-e", "no_proxy=",
			)
		}
	}

	// Only explicit read-only workspace/input bind when requested by caller.
	if ws := strings.TrimSpace(cfg.WorkspaceRO); ws != "" {
		args = append(args, "-v", ws+":/workspace:ro", "-w", "/workspace")
	}

	args = append(args, cfg.Image, cfg.Binary)
	args = append(args, cfg.Args...)
	return args
}

// buildBubblewrapArgs constructs hardened Linux bubblewrap arguments invoking
// the tool binary directly (no sh -c interpolation).
func buildBubblewrapArgs(binaryPath string, toolArgs []string, egressPolicy string) []string {
	args := []string{
		"--ro-bind", "/usr", "/usr",
		"--ro-bind", "/lib", "/lib",
		"--ro-bind", "/bin", "/bin",
		"--ro-bind", "/etc", "/etc",
		"--dev", "/dev",
		"--proc", "/proc",
		"--tmpfs", "/tmp",
		"--tmpfs", "/root",
		"--unshare-pid",
		"--unshare-ipc",
		"--die-with-parent",
	}
	if _, err := os.Stat("/lib64"); err == nil {
		args = append(args, "--ro-bind", "/lib64", "/lib64")
	}
	if egressPolicy == EgressPolicyNone {
		args = append(args, "--unshare-net")
	}
	args = append(args, "--", binaryPath)
	args = append(args, toolArgs...)
	return args
}

// killContainer sends a stop/kill signal to an ephemeral Podman/Docker container.
func killContainer(runtime, name string) {
	if (runtime != RuntimePodman && runtime != RuntimeDocker) || name == "" {
		return
	}
	bin, err := exec.LookPath(runtime)
	if err != nil {
		return
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	_ = exec.CommandContext(ctx, bin, "kill", name).Run()
}
