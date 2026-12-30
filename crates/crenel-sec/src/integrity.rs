use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityReport {
    pub valid: bool,
    pub manifest_path: String,
    pub total_files: usize,
    pub verified: usize,
    pub mismatched: Vec<String>,
    pub missing: Vec<String>,
    pub untracked: Vec<String>,
}

fn sha256_file(path: &Path) -> Result<String, std::io::Error> {
    let bytes = fs::read(path)?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Ok(hex::encode(h.finalize()))
}

pub fn collect_catalog_files(catalog_dir: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let tools_dir = catalog_dir.join("tools");
    if let Ok(rd) = fs::read_dir(&tools_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Ok(rel) = p.strip_prefix(catalog_dir) {
                    if let Ok(digest) = sha256_file(&p) {
                        map.insert(rel.display().to_string(), digest);
                    }
                }
            }
        }
    }
    let skills_dir = catalog_dir.join("skills");
    if let Ok(rd) = fs::read_dir(&skills_dir) {
        for entry in rd.flatten() {
            let md = entry.path().join("SKILL.md");
            if md.is_file() {
                if let Ok(rel) = md.strip_prefix(catalog_dir) {
                    if let Ok(digest) = sha256_file(&md) {
                        map.insert(rel.display().to_string(), digest);
                    }
                }
            }
        }
    }
    map
}

pub fn write_manifest(catalog_dir: &Path) -> Result<usize, String> {
    let files = collect_catalog_files(catalog_dir);
    let mut out = String::new();
    for (rel, digest) in &files {
        out.push_str(&format!("{digest}  {rel}\n"));
    }
    let path = catalog_dir.join("checksums.sha256");
    fs::write(&path, out).map_err(|e| e.to_string())?;
    Ok(files.len())
}

pub fn verify_manifest(catalog_dir: &Path) -> IntegrityReport {
    let manifest_path = catalog_dir.join("checksums.sha256");
    let current = collect_catalog_files(catalog_dir);
    let Ok(raw) = fs::read_to_string(&manifest_path) else {
        return IntegrityReport {
            valid: false,
            manifest_path: manifest_path.display().to_string(),
            total_files: current.len(),
            verified: 0,
            mismatched: Vec::new(),
            missing: vec!["checksums.sha256".into()],
            untracked: current.keys().cloned().collect(),
        };
    };

    let mut expected = BTreeMap::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some((hash, rel)) = t.split_once("  ") {
            expected.insert(rel.trim().to_string(), hash.trim().to_string());
        }
    }

    let mut verified = 0usize;
    let mut mismatched = Vec::new();
    let mut missing = Vec::new();
    for (rel, exp_hash) in &expected {
        match current.get(rel) {
            Some(act_hash) if act_hash == exp_hash => verified += 1,
            Some(_) => mismatched.push(rel.clone()),
            None => missing.push(rel.clone()),
        }
    }
    let untracked: Vec<String> = current
        .keys()
        .filter(|k| !expected.contains_key(*k))
        .cloned()
        .collect();

    let valid = mismatched.is_empty() && missing.is_empty() && untracked.is_empty();
    IntegrityReport {
        valid,
        manifest_path: manifest_path.display().to_string(),
        total_files: expected.len(),
        verified,
        mismatched,
        missing,
        untracked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_repo_catalog_and_detects_tampering() {
        let tmp = std::env::temp_dir().join(format!("crenel-integ-{}", std::process::id()));
        let tools = tmp.join("tools");
        fs::create_dir_all(&tools).unwrap();
        let pack = tools.join("sample.json");
        fs::write(&pack, b"[]").unwrap();
        write_manifest(&tmp).unwrap();
        assert!(verify_manifest(&tmp).valid);

        fs::write(&pack, b"[{\"tampered\":true}]").unwrap();
        let rep = verify_manifest(&tmp);
        assert!(!rep.valid);
        assert_eq!(rep.mismatched.len(), 1);
        let _ = fs::remove_dir_all(&tmp);
    }
}
