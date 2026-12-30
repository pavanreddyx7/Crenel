package main

import (
	"os/exec"
	"strings"
)

type RuntimeStatus struct {
	Online    bool   `json:"online"`
	Preferred string `json:"preferred"`
	Bwrap     bool   `json:"bwrap"`
	Podman    bool   `json:"podman"`
	Docker    bool   `json:"docker"`
	BwrapVer  string `json:"bwrap_version,omitempty"`
}

func detectRuntimes() RuntimeStatus {
	st := RuntimeStatus{Online: true, Preferred: "direct"}
	if p, err := exec.LookPath("bwrap"); err == nil && p != "" {
		st.Bwrap = true
		st.Preferred = "bubblewrap"
		if out, err := exec.Command(p, "--version").CombinedOutput(); err == nil {
			st.BwrapVer = strings.TrimSpace(string(out))
		}
	}
	if p, err := exec.LookPath("podman"); err == nil && p != "" {
		st.Podman = true
		if st.Preferred == "direct" {
			st.Preferred = "podman"
		}
	}
	if p, err := exec.LookPath("docker"); err == nil && p != "" {
		st.Docker = true
		if st.Preferred == "direct" {
			st.Preferred = "docker"
		}
	}
	return st
}
