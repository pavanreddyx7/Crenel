package main

import (
	"fmt"
	"os/exec"
	"strings"
)

const (
	RuntimeAuto       = "auto"
	RuntimeBubblewrap = "bubblewrap"
	RuntimePodman     = "podman"
	RuntimeDocker     = "docker"
	RuntimeDirect     = "direct"
)

type RuntimeStatus struct {
	Online    bool   `json:"online"`
	Preferred string `json:"preferred"`
	Bwrap     bool   `json:"bwrap"`
	Podman    bool   `json:"podman"`
	Docker    bool   `json:"docker"`
	BwrapVer  string `json:"bwrap_version,omitempty"`
	PodmanVer string `json:"podman_version,omitempty"`
	DockerVer string `json:"docker_version,omitempty"`
}

func detectRuntimes() RuntimeStatus {
	st := RuntimeStatus{Online: true, Preferred: RuntimeDirect}
	if p, err := exec.LookPath("podman"); err == nil && p != "" {
		st.Podman = true
		if out, err := exec.Command(p, "--version").CombinedOutput(); err == nil {
			st.PodmanVer = firstNonEmptyLine(string(out))
		}
	}
	if p, err := exec.LookPath("docker"); err == nil && p != "" {
		st.Docker = true
		if out, err := exec.Command(p, "--version").CombinedOutput(); err == nil {
			st.DockerVer = firstNonEmptyLine(string(out))
		}
	}
	if p, err := exec.LookPath("bwrap"); err == nil && p != "" {
		st.Bwrap = true
		if out, err := exec.Command(p, "--version").CombinedOutput(); err == nil {
			st.BwrapVer = firstNonEmptyLine(string(out))
		}
	}

	// Stage 4 fallback order: podman -> docker -> bubblewrap -> direct
	switch {
	case st.Podman:
		st.Preferred = RuntimePodman
	case st.Docker:
		st.Preferred = RuntimeDocker
	case st.Bwrap:
		st.Preferred = RuntimeBubblewrap
	default:
		st.Preferred = RuntimeDirect
	}
	return st
}

// normalizeRuntimeMode sanitizes requested runtime strings, defaulting empty to "auto".
func normalizeRuntimeMode(requested string) (string, error) {
	switch strings.ToLower(strings.TrimSpace(requested)) {
	case "", RuntimeAuto:
		return RuntimeAuto, nil
	case RuntimePodman:
		return RuntimePodman, nil
	case RuntimeDocker:
		return RuntimeDocker, nil
	case RuntimeBubblewrap, "bwrap":
		return RuntimeBubblewrap, nil
	default:
		return "", fmt.Errorf("unsupported runtime '%s' (expected auto, bubblewrap, podman, or docker)", requested)
	}
}

// resolveRuntime selects the actual execution runtime and returns an optional
// fallback note when the requested runtime is unavailable. Isolation downgrades
// are always reported explicitly rather than silently hidden.
func resolveRuntime(requested string, st RuntimeStatus) (string, string) {
	mode, err := normalizeRuntimeMode(requested)
	if err != nil {
		mode = RuntimeAuto
	}

	order := []string{RuntimePodman, RuntimeDocker, RuntimeBubblewrap}
	switch mode {
	case RuntimePodman:
		order = []string{RuntimePodman, RuntimeDocker, RuntimeBubblewrap}
	case RuntimeDocker:
		order = []string{RuntimeDocker, RuntimePodman, RuntimeBubblewrap}
	case RuntimeBubblewrap:
		order = []string{RuntimeBubblewrap, RuntimePodman, RuntimeDocker}
	}

	available := map[string]bool{
		RuntimePodman:     st.Podman,
		RuntimeDocker:     st.Docker,
		RuntimeBubblewrap: st.Bwrap,
	}

	for _, candidate := range order {
		if available[candidate] {
			if mode != RuntimeAuto && candidate != mode {
				return candidate, fmt.Sprintf("requested runtime '%s' unavailable; fell back to '%s'", mode, candidate)
			}
			return candidate, ""
		}
	}

	if mode == RuntimeAuto {
		return RuntimeDirect, "no container or bubblewrap runtime available; executed directly without container isolation"
	}
	return RuntimeDirect, fmt.Sprintf("requested runtime '%s' and fallbacks unavailable; executed directly without container isolation", mode)
}
