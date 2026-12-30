---
name: blue-team-ir-triage
description: Defensive incident response, Sigma/YARA rule authoring, evidence preservation, and root-cause remediation workflow.
---

# Blue Team IR & Triage Playbook

1. **Preserve Evidence First:** Store raw logs, headers, and IOCs inside Crenel's SHA-256 **Evidence Vault** before modifying hosts.
2. **Scope & Containment:** Restrict outbound access via firewall/`nftables` or `bwrap` isolation before running untrusted artifacts.
3. **Hunt & Correlate:** Use `yara`, `sigma`, `zeek`, `suricata`, `chainsaw`, and `hayabusa` to map timeline entries across endpoints.
4. **Convert Findings to Rules:** Draft minimal detection rules and configuration patches, review diffs in **Review**, and verify chain integrity (`crenel audit verify`).
