---
name: cloud-k8s-hardening
description: Harden Terraform, Dockerfiles, Kubernetes manifests, IAM policies, and container supply chains against CIS Benchmarks.
---

# Cloud & Kubernetes Hardening Playbook

1. **IaC Static Review:** Run `trivy`, `checkov`, `tfsec`, and `hadolint` in SARIF/JSON mode and ingest results into Crenel Findings DB.
2. **IAM Least Privilege:** Flag wildcard actions/resources (`*:*`), long-lived access keys, and cross-account trust policies missing `ExternalId`.
3. **Pod Security:** Enforce `runAsNonRoot: true`, `allowPrivilegeEscalation: false`, `readOnlyRootFilesystem: true`, dropped Linux capabilities, and seccomp `RuntimeDefault`.
4. **Network Policies:** Confirm default-deny ingress/egress policies exist per namespace.
5. **Supply Chain:** Verify SBOM generation (`syft`/`cdxgen`), image signing (`cosign`), and pinned base image digests.
